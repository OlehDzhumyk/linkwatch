//! The record of the home network (docs/design/home-mode.md §6), as the web layer holds it. The binary
//! gives the file reader (`lw_config::home`; this crate does not import it). The holder reads the
//! file again when its stamp changes, as the key file. No line logs a value from the file.
//!
//! | file | home mode |
//! |---|---|
//! | none | off |
//! | good | as the record says |
//! | bad, or not readable | off, and one warning for each change of the file |

use crate::model::HomeRecord;
use crate::token::{Stamp, stamp};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the file holds, from the reader of the binary.
pub enum HomeRead {
    Missing,
    Good(HomeRecord),
    /// Why the file gives no record. Never holds a value from the file.
    Bad(String),
}

/// The home file of a server and the function of the binary that reads it.
#[derive(Clone)]
pub struct HomeStore {
    pub path: PathBuf,
    /// Least time between two looks at the file (`limits::TOKEN_FILE_RECHECK_S`; 0 in tests).
    pub recheck: Duration,
    pub read: fn(&Path) -> HomeRead,
}

#[derive(Default)]
struct State {
    checked: Option<Instant>,
    /// The stamp at the last read; the outer None: never read.
    read_at: Option<Option<Stamp>>,
    record: Option<HomeRecord>,
}

/// The record of a server.
pub(crate) struct Home {
    store: Option<HomeStore>,
    state: Mutex<State>,
}

impl Home {
    pub(crate) fn new(store: Option<HomeStore>) -> Self {
        Self { store, state: Mutex::default() }
    }

    /// The record of now. None: no file, a bad one, or a server without a data directory.
    pub(crate) fn record(&self) -> Option<HomeRecord> {
        let store = self.store.as_ref()?;
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.checked.is_none_or(|t| t.elapsed() >= store.recheck) {
            s.refresh(store);
        }
        s.record.clone()
    }
}

impl State {
    /// Reads the file when it changed.
    fn refresh(&mut self, store: &HomeStore) {
        self.checked = Some(Instant::now());
        let now = Some(stamp(&store.path));
        if now == self.read_at {
            return;
        }
        self.read_at = now;
        self.record = match (store.read)(&store.path) {
            HomeRead::Missing => None,
            HomeRead::Good(r) => Some(r),
            HomeRead::Bad(why) => {
                tracing::warn!("web: home network file not valid ({why}); home mode is off; run `linkwatch check`");
                None
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Live;
    use crate::pairing_routes::log_tests::capture;
    use crate::token::{TokenFile, TokenRead};
    use crate::{AppState, WebRouterOpts, log_access};

    const GOOD: &str = include_str!("../../../testdata/compat/web-home-v1.toml");

    fn read(path: &Path) -> HomeRead {
        match lw_config::home::read(path) {
            lw_config::home::HomeRead::Missing => HomeRead::Missing,
            lw_config::home::HomeRead::Good(r) => HomeRead::Good(r),
            lw_config::home::HomeRead::Bad(why) | lw_config::home::HomeRead::NoAccess(why) => HomeRead::Bad(why),
        }
    }

    fn write(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
    }

    /// A bad file is "off" with one warning for each change, however often a request asks, and no
    /// line at any level holds the SSID, the MAC or the owner fingerprint.
    #[test]
    fn a_bad_file_turns_home_mode_off_with_one_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = lw_config::home::path(dir.path());
        let home = Home::new(Some(HomeStore { path: path.clone(), recheck: Duration::ZERO, read }));
        let (lines, _g) = capture();
        let steps = [
            ("no file", None, false, 0),
            ("good", Some(GOOD.to_string()), true, 0),
            ("a future version", Some(GOOD.replace("version = 1", "version = 27")), false, 1),
            ("good again", Some(format!("{GOOD}\n")), true, 1),
            ("empty", Some(String::new()), false, 2),
            ("an SSID in the wrong place", Some(GOOD.replace("enabled = true", "enabled = \"TestNet\"")), false, 3),
        ];
        for (case, text, on, warnings) in steps {
            if let Some(t) = text {
                write(&path, &t);
            }
            for _ in 0..3 {
                assert_eq!(home.record().is_some_and(|r| r.enabled), on, "{case}");
            }
            let warned = lines.visible().iter().filter(|t| t.contains("home mode is off")).count();
            assert_eq!(warned, warnings, "{case}: {:?}", lines.visible());
        }
        for (level, t) in lines.lines() {
            for private in ["TestNet", "00:00:5e", "0123456789abcdef"] {
                assert!(!t.contains(private), "a {level} line holds {private}: {t}");
            }
        }
    }

    /// The service looks at the file at its start, so the journal has the warning before a request.
    /// "On" needs an owner token: an open UI and a locked one have no home mode (§3).
    #[test]
    fn the_start_of_the_server_says_the_state_of_the_file() {
        let token = || Some("owner-token-0123456789".to_string());
        let locked = || TokenFile { path: "none".into(), recheck: Duration::ZERO, read: |_| TokenRead::Missing, open_if_missing: false };
        let rows = [
            ("token", GOOD, token(), None, Some("home mode is on")),
            ("open", GOOD, None, None, None),
            ("locked", GOOD, None, Some(locked()), None),
            ("bad file, token", "no toml", token(), None, Some("home mode is off")),
            ("bad file, open", "no toml", None, None, Some("home mode is off")),
        ];
        for (case, text, token, token_file, want) in rows {
            let dir = tempfile::tempdir().unwrap();
            let path = lw_config::home::path(dir.path());
            write(&path, text);
            let home = Some(HomeStore { path, recheck: Duration::ZERO, read });
            let opts = WebRouterOpts { home, token_file, ..Default::default() };
            let (_stop, stop) = tokio::sync::watch::channel(false);
            let (lines, _g) = capture();
            let st = AppState::new(Live::new(), dir.path().into(), None, token, None, opts, stop);
            log_access(([127, 0, 0, 1], 8080).into(), &st);
            let shown = lines.visible();
            let said: Vec<&String> = shown.iter().filter(|t| t.contains("home mode")).collect();
            assert_eq!(said.len(), usize::from(want.is_some()), "{case}: {shown:?}");
            assert!(want.is_none_or(|w| said[0].contains(w)) && !shown.concat().contains("TestNet"), "{case}: {shown:?}");
        }
    }
}

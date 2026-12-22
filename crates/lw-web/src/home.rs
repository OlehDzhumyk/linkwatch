//! The record of the home network (docs/design/home-mode.md §6), as the web layer holds it. The binary
//! gives the file reader and writer (`lw_config::home`; this crate does not import it). The holder
//! reads the file again when its stamp changes, as the key file. No line logs a value from the file.
//!
//! | file | home mode |
//! |---|---|
//! | none | off |
//! | good | as the record says |
//! | bad, or not readable | off, and one warning for each change of the file; each look reads it again, so one failed read of a good record heals |
//!
//! `home_state` has the state of a request; the rights are state table 5 in [`caller`](crate::caller).

use crate::everyone::RouteReader;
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

/// The home file of a server and the functions of the binary for it.
#[derive(Clone)]
pub struct HomeStore {
    pub path: PathBuf,
    /// Least time between two looks at the file (`limits::TOKEN_FILE_RECHECK_S`; 0 in tests).
    pub recheck: Duration,
    pub read: fn(&Path) -> HomeRead,
    /// Writes atomically; refuses a record that the reader would call bad.
    pub write: fn(&Path, &HomeRecord) -> Result<(), String>,
    /// The clock of `HomeFacts::read_boot_ns`.
    pub boot_ns: fn() -> u64,
    /// `[intervals] scan_s`: the longest time between two Wi-Fi scans. 0: no scan.
    pub scan_s: u64,
    /// The route back to a peer (rule E5); it runs on a blocking thread. None: no access without a key.
    pub route: Option<RouteReader>,
}

/// What the holder has from the file.
#[derive(Clone, Default)]
pub(crate) enum Held {
    #[default]
    Missing,
    Good(HomeRecord),
    Bad,
}

impl Held {
    /// The record; a bad file counts as none.
    pub(crate) fn record(&self) -> Option<&HomeRecord> {
        match self {
            Self::Good(r) => Some(r),
            Self::Missing | Self::Bad => None,
        }
    }
}

/// Why a change of the record was not made. The old record stays.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HomeError {
    /// This server has no data directory.
    Unavailable,
    /// The network of now does not allow it: the reason for the person who asked.
    Refused(String),
    Write(String),
}

#[derive(Default)]
struct State {
    checked: Option<Instant>,
    /// The stamp at the last read; the outer None: never read.
    read_at: Option<Option<Stamp>>,
    held: Held,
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

    pub(crate) fn store(&self) -> Option<&HomeStore> {
        self.store.as_ref()
    }

    /// The record of now. None: no file, a bad one, or a server without a data directory.
    pub(crate) fn record(&self) -> Option<HomeRecord> {
        self.held().record().cloned()
    }

    pub(crate) fn held(&self) -> Held {
        let Some(store) = &self.store else { return Held::Missing };
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.checked.is_none_or(|t| t.elapsed() >= store.recheck) {
            s.refresh(store);
        }
        s.held.clone()
    }

    /// Runs `f` on the file as it is now and writes the record that it gives; None writes nothing. One
    /// change at a time: `f` and the write are under the lock. After a failed write the old record counts.
    pub(crate) fn change(&self, f: impl FnOnce(&HomeStore, &Held) -> Result<Option<HomeRecord>, HomeError>) -> Result<(), HomeError> {
        let store = self.store.as_ref().ok_or(HomeError::Unavailable)?;
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.refresh(store);
        let Some(record) = f(store, &s.held)? else { return Ok(()) };
        (store.write)(&store.path, &record).map_err(HomeError::Write)?;
        s.read_at = Some(stamp(&store.path));
        s.held = Held::Good(record);
        Ok(())
    }

    /// Home mode off. A bad file is replaced: it could be a good record again at the next read.
    pub(crate) fn turn_off(&self) -> Result<(), HomeError> {
        self.change(|_, held| {
            Ok(match held {
                Held::Missing => None,
                Held::Good(r) => r.enabled.then(|| r.turned_off()),
                Held::Bad => Some(HomeRecord::default()),
            })
        })
    }

    /// Ends the choice "everyone" ("Revoke all"). Home mode stays on. A bad file is replaced as in
    /// [`Self::turn_off`]: the choice could be in it.
    pub(crate) fn end_everyone(&self) -> Result<(), HomeError> {
        if self.store.is_none() {
            return Ok(());
        }
        self.change(|_, held| {
            Ok(match held {
                Held::Missing => None,
                Held::Good(r) => r.everyone_for.is_some().then(|| r.without_everyone()),
                Held::Bad => Some(HomeRecord::default()),
            })
        })
    }

    /// Ends the choice "everyone" of each owner token but `owner` (its fingerprint; None: no token now).
    pub(crate) fn end_everyone_of_others(&self, owner: Option<&str>) -> Result<(), HomeError> {
        self.change(|_, held| {
            Ok(held.record().filter(|r| r.everyone_for.is_some() && !r.everyone_on(owner)).map(HomeRecord::without_everyone))
        })
    }
}

impl State {
    /// Reads the file when it changed, and each time while it is bad: a read can fail alone (no free
    /// file handle), and then the file does not change (task 0571).
    fn refresh(&mut self, store: &HomeStore) {
        self.checked = Some(Instant::now());
        let now = Some(stamp(&store.path));
        let changed = now != self.read_at;
        let was_bad = matches!(self.held, Held::Bad);
        if !changed && !was_bad {
            return;
        }
        self.read_at = now;
        self.held = match (store.read)(&store.path) {
            HomeRead::Missing => Held::Missing,
            HomeRead::Good(r) => Held::Good(r),
            HomeRead::Bad(why) => {
                if changed {
                    tracing::warn!("web: home network file not valid ({why}); home mode is off; run `linkwatch check`");
                }
                Held::Bad
            }
        };
        if was_bad && self.held.record().is_some() {
            tracing::info!("web: the home network file is valid again");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Live;
    use crate::pairing_routes::log_tests::capture;
    use crate::test_keys::home_store;
    use crate::token::{TokenFile, TokenRead};
    use crate::{AppState, WebRouterOpts, log_access};

    const GOOD: &str = include_str!("../../../testdata/compat/web-home-v1.toml");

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
        let home = Home::new(Some(home_store(dir.path())));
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

    /// A read can fail while the file is good and does not change: the next look finds the record, also for
    /// a change. One warning, however often it fails.
    #[test]
    fn a_failed_read_of_a_good_record_is_tried_again() {
        thread_local! { static FAILS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
        let dir = tempfile::tempdir().unwrap();
        write(&lw_config::home::path(dir.path()), GOOD);
        let read = |p: &Path| {
            if FAILS.get() == 0 {
                return (home_store(Path::new("")).read)(p);
            }
            FAILS.set(FAILS.get() - 1);
            HomeRead::Bad("cannot read web-home.toml: too many open files".into())
        };
        for failures in [1, 3] {
            let home = Home::new(Some(HomeStore { read, ..home_store(dir.path()) }));
            let (lines, _g) = capture();
            FAILS.set(failures);
            for n in 0..failures {
                assert!(home.record().is_none(), "failed read {n} of {failures}");
            }
            assert!(home.record().is_some_and(|r| r.enabled), "after {failures} failed reads");
            let warned = lines.visible().iter().filter(|t| t.contains("home mode is off")).count();
            assert_eq!(warned, 1, "{:?}", lines.visible());
        }
        // "Off" in the moment of the failure stays off: the good record does not come back.
        let home = Home::new(Some(HomeStore { read, ..home_store(dir.path()) }));
        FAILS.set(1);
        assert_eq!(home.turn_off(), Ok(()));
        assert!(home.record().is_none_or(|r| !r.enabled));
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
            write(&lw_config::home::path(dir.path()), text);
            let home = Some(home_store(dir.path()));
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

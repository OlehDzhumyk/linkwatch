//! May this user read the data folder and a session in it (task 0524)? A folder that the user may
//! not read is not "not found" and not an empty list. The rest of the crate reads what it can and
//! skips what it cannot, so a CLI command asks here first.
//!
//! Each function takes the question as a [`Probe`]: root reads every folder, so a test that runs
//! as root gives its own.

use crate::model::SessionMeta;
use crate::store;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

/// Can this user read the folder? [`probe`] is the real one.
pub type Probe = fn(&Path) -> io::Result<()>;

/// Why there is no session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSession {
    Missing,
    Denied,
}

/// Lists the folder and opens its `meta.json`. No such file is no error: the data folder has none.
pub fn probe(dir: &Path) -> io::Result<()> {
    std::fs::read_dir(dir)?;
    match File::open(dir.join(store::META_FILE)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn denied(dir: &Path, probe: Probe) -> bool {
    probe(dir).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
}

/// The folder that a session argument names ([`crate::session_path`]).
pub fn named(data_dir: &Path, name: &str, probe: Probe) -> Result<PathBuf, NoSession> {
    let dir = crate::session_path(data_dir, name);
    if denied(&dir, probe) {
        return Err(NoSession::Denied);
    }
    if dir.is_dir() {
        return Ok(dir);
    }
    // The argument can also be a path that this user may not follow. A bare id is no path: in a
    // current folder that this user may not search, each name is "denied" and says nothing.
    Err(if !is_bare(name) && denied(Path::new(name), probe) { NoSession::Denied } else { NoSession::Missing })
}

/// One name without a folder: a session id, or a bundle key (`evidence`).
fn is_bare(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None))
}

/// The sessions of a data folder.
pub struct Listing {
    /// With a readable `meta.json`, oldest first.
    pub sessions: Vec<(PathBuf, SessionMeta)>,
    /// The time stamps of the session folders that this user may not read, sorted. Another folder
    /// that cannot be read (`lost+found`) is no session.
    pub denied: Vec<String>,
}

/// The sessions in `data_dir`. `Err`: this user may not read the data folder itself.
pub fn list(data_dir: &Path, probe: Probe) -> Result<Listing, NoSession> {
    if denied(data_dir, probe) {
        return Err(NoSession::Denied);
    }
    let folders = std::fs::read_dir(data_dir).into_iter().flatten().flatten().map(|e| e.path());
    let (mut closed, mut stamps) = (Vec::new(), Vec::new());
    for (dir, stamp) in folders.filter_map(|d| stamp(&d).map(|s| (d, s))) {
        if denied(&dir, probe) {
            closed.push(dir);
            stamps.push(stamp);
        }
    }
    stamps.sort();
    let mut sessions = store::read::sessions(data_dir);
    sessions.retain(|(d, _)| !closed.contains(d));
    Ok(Listing { sessions, denied: stamps })
}

/// The session that started last (a command names no session). `Denied` when a folder that this
/// user may not read can be a newer one: an older session in its place would be a wrong answer.
pub fn newest(data_dir: &Path, probe: Probe) -> Result<PathBuf, NoSession> {
    let all = list(data_dir, probe)?;
    let newest = all.sessions.into_iter().max_by_key(|(_, m)| m.started);
    match (newest, all.denied.last()) {
        (Some((dir, meta)), last) if last.is_none_or(|l| *l < meta.started.format(STAMP).to_string()) => Ok(dir),
        (None, None) => Err(NoSession::Missing),
        _ => Err(NoSession::Denied),
    }
}

/// The time stamp at the start of a session folder name (`lw_store::session_id::build`).
const STAMP: &str = "%Y%m%dT%H%M%SZ";
const STAMP_LEN: usize = 16;

fn stamp(dir: &Path) -> Option<String> {
    let stamp = dir.file_name()?.to_str()?.get(..STAMP_LEN)?;
    chrono::NaiveDateTime::parse_from_str(stamp, STAMP).ok().map(|_| stamp.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::synth::{self, SynthSession};
    use chrono::{DateTime, TimeZone, Utc};

    /// A folder with this file is closed for the user of the test (also when root runs it).
    const CLOSED: &str = "closed";

    fn user(dir: &Path) -> io::Result<()> {
        if dir.join(CLOSED).exists() { Err(ErrorKind::PermissionDenied.into()) } else { probe(dir) }
    }

    fn at(hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 3, 1, hour, 0, 0).unwrap()
    }

    fn session(data: &Path, hour: u32, closed: bool) -> PathBuf {
        let name = store::session_id::build(at(hour), Some("a"));
        let s = SynthSession::create(data, &synth::meta(&name, at(hour)), at(hour)).unwrap();
        let dir = s.dir().to_path_buf();
        s.finish().unwrap();
        if closed {
            std::fs::write(dir.join(CLOSED), "").unwrap();
        }
        dir
    }

    /// One closed session among readable ones: the list has the readable ones and the closed one
    /// apart. The newest session is an answer only when the closed one is older.
    #[test]
    fn a_closed_session_is_not_silent_and_never_replaced_by_an_older_one() {
        for (closed_hour, newest_ok) in [(9, true), (11, false)] {
            let data = tempfile::tempdir().unwrap();
            let open = session(data.path(), 10, false);
            session(data.path(), closed_hour, true);
            let lost = data.path().join("lost+found");
            std::fs::create_dir(&lost).unwrap();
            std::fs::write(lost.join(CLOSED), "").unwrap();
            let all = list(data.path(), user).unwrap();
            assert_eq!(all.sessions.iter().map(|(d, _)| d).collect::<Vec<_>>(), [&open]);
            assert_eq!(all.denied, [at(closed_hour).format(STAMP).to_string()], "lost+found is no session");
            assert_eq!(newest(data.path(), user), if newest_ok { Ok(open) } else { Err(NoSession::Denied) }, "{closed_hour}");
        }
    }

    /// Review 0604 r1 f1: the user may not search the current folder, so the system says "denied" for
    /// each relative path. A bare name is an id under the data folder: missing there is missing. A
    /// relative path of two parts is never an id, so the user must know that it was not looked at.
    #[test]
    fn a_closed_current_folder_does_not_make_a_bare_name_denied() {
        let relative_closed: Probe = |d| if d.is_relative() { Err(ErrorKind::PermissionDenied.into()) } else { user(d) };
        let data = tempfile::tempdir().unwrap();
        let open = session(data.path(), 10, false);
        let closed = session(data.path(), 9, true);
        let id = |d: &Path| d.file_name().unwrap().to_str().unwrap().to_owned();
        for (name, want) in [
            ("outage-1".to_owned(), Err(NoSession::Missing)),
            (id(&open), Ok(open.clone())),
            (id(&closed), Err(NoSession::Denied)),
            (closed.to_str().unwrap().to_owned(), Err(NoSession::Denied)),
            ("folder/outage-1".to_owned(), Err(NoSession::Denied)),
            ("./outage-1".to_owned(), Err(NoSession::Denied)),
        ] {
            assert_eq!(named(data.path(), &name, relative_closed), want, "{name}");
        }
    }

    #[test]
    fn a_missing_folder_is_missing_and_a_closed_one_is_denied() {
        let data = tempfile::tempdir().unwrap();
        let gone = data.path().join("gone");
        assert_eq!(newest(&gone, user), Err(NoSession::Missing));
        assert_eq!(newest(data.path(), user), Err(NoSession::Missing), "no session yet");
        assert_eq!(named(data.path(), "gone", user), Err(NoSession::Missing));
        assert_eq!(named(&gone, "x", user), Err(NoSession::Missing));
        let dir = session(data.path(), 10, true);
        for name in [dir.to_str().unwrap(), dir.file_name().unwrap().to_str().unwrap()] {
            assert_eq!(named(data.path(), name, user), Err(NoSession::Denied), "{name}");
            assert_eq!(named(data.path(), name, probe), Ok(dir.clone()), "{name}");
        }
        std::fs::write(data.path().join(CLOSED), "").unwrap();
        assert_eq!(newest(data.path(), user), Err(NoSession::Denied));
        assert!(list(data.path(), user).is_err());
    }
}

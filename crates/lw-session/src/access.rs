//! May this user read the data folder and a session in it (task 0524)? A folder that the user may
//! not read is not "not found" and not an empty list. The rest of the crate reads what it can and
//! skips what it cannot, so a CLI command asks here first.
//!
//! Each function takes its questions to the system as a [`Probe`]: root reads every folder, so a
//! test that runs as root gives its own.

use crate::model::SessionMeta;
use crate::store;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

/// The questions to the system. [`SYSTEM`] has the real ones.
#[derive(Debug, Clone, Copy)]
pub struct Probe {
    /// Is it a folder? "No" also when this user may not search a folder on the way to it.
    pub is_dir: fn(&Path) -> bool,
    /// Can this user read the folder?
    pub read: fn(&Path) -> io::Result<()>,
    /// Is there an entry of this name? A link at the end is not followed, so for a bare name
    /// "denied" is about the current folder and not about the target of the link.
    pub look: fn(&Path) -> io::Result<()>,
}

pub const SYSTEM: Probe = Probe { is_dir: Path::is_dir, read: probe, look: |p| std::fs::symlink_metadata(p).map(|_| ()) };

/// Why there is no session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSession {
    Missing,
    Denied,
    /// No such id under the data folder, and this user may not search the current folder: a folder
    /// of this name can be there.
    NotSearched,
}

/// Lists the folder and opens its `meta.json`. No such file is no error: the data folder has none.
pub fn probe(dir: &Path) -> io::Result<()> {
    std::fs::read_dir(dir)?;
    match File::open(dir.join(store::META_FILE)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn is_denied(answer: io::Result<()>) -> bool {
    answer.is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
}

fn denied(dir: &Path, probe: Probe) -> bool {
    is_denied((probe.read)(dir))
}

/// The folder that a session argument names ([`crate::session_path`]).
pub fn named(data_dir: &Path, name: &str, probe: Probe) -> Result<PathBuf, NoSession> {
    let dir = crate::path_or_id(data_dir, name, probe.is_dir);
    if denied(&dir, probe) {
        return Err(NoSession::Denied);
    }
    if (probe.is_dir)(&dir) {
        return Ok(dir);
    }
    // A closed data folder is the reason for each relative argument, also for one that is no id.
    let path = Path::new(name);
    let no_id = path.is_relative() && !crate::can_be_id(path);
    Err(if no_id && denied(data_dir, probe) { NoSession::Denied } else { why_none(name, probe) })
}

/// Why the argument `name`, which is no session under the data folder, is no session as a path.
/// In a current folder that this user may not search, each relative path is "denied". For a bare
/// name that says nothing: it can be an id or a bundle key.
pub fn why_none(name: &str, probe: Probe) -> NoSession {
    let path = Path::new(name);
    if is_bare(name) && is_denied((probe.look)(path)) {
        NoSession::NotSearched
    } else if denied(path, probe) {
        NoSession::Denied
    } else {
        NoSession::Missing
    }
}

/// One name without a folder: a session id, or a bundle key (`evidence`). `sess/` is a path, but
/// `components` drops the last separator.
fn is_bare(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    !name.contains(std::path::is_separator) && matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None))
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

    const USER: Probe = Probe { read: user, ..SYSTEM };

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
            let all = list(data.path(), USER).unwrap();
            assert_eq!(all.sessions.iter().map(|(d, _)| d).collect::<Vec<_>>(), [&open]);
            assert_eq!(all.denied, [at(closed_hour).format(STAMP).to_string()], "lost+found is no session");
            assert_eq!(newest(data.path(), USER), if newest_ok { Ok(open) } else { Err(NoSession::Denied) }, "{closed_hour}");
        }
    }

    /// The system for a user who may not search the current folder: "denied" for each relative path.
    const CLOSED_HERE: Probe = Probe {
        is_dir: |d| d.is_absolute() && d.is_dir(),
        read: |d| if d.is_absolute() { user(d) } else { no_relative(d) },
        look: no_relative,
    };
    /// Each name in the current folder is a link to a session in a closed folder.
    const LINKS_HERE: Probe = Probe { look: |_| Ok(()), ..CLOSED_HERE };

    fn no_relative(d: &Path) -> io::Result<()> {
        // The system looks at no folder for an empty path.
        Err(if d.as_os_str().is_empty() { ErrorKind::NotFound } else { ErrorKind::PermissionDenied }.into())
    }

    /// Tasks 0604 and 0606: the reason is true for each kind of argument and current folder. The
    /// current folder of the test itself is the open one: it has the folder `src`.
    #[test]
    fn the_reason_is_true_for_each_argument_and_current_folder() {
        const DENIED: Result<PathBuf, NoSession> = Err(NoSession::Denied);
        const MISSING: Result<PathBuf, NoSession> = Err(NoSession::Missing);
        const NOT_SEARCHED: Result<PathBuf, NoSession> = Err(NoSession::NotSearched);
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let open = session(&data, 10, false);
        let closed = session(&data, 9, true);
        // Folders that `x/..` and `../lw-0608` would reach from the data folder.
        for dir in [data.join("x"), tmp.path().join("lw-0608")] {
            std::fs::create_dir(dir).unwrap();
        }
        let (open_id, closed_id) = (open.file_name().unwrap().to_str().unwrap(), closed.file_name().unwrap().to_str().unwrap());
        let (gone, open_slash, open_dot, open_up) =
            (data.join("gone"), format!("{open_id}/"), format!("./{open_id}"), format!("x/../{open_id}"));
        let here = |p: &str| Ok(PathBuf::from(p));
        // Argument; then the current folder: open, closed, with links to a closed session.
        let rows = [
            (open_id, [Ok(open.clone()), Ok(open.clone()), Ok(open.clone())]),
            (&open_slash, [Ok(open.clone()), Ok(open.clone()), Ok(open.clone())]),
            (&open_dot, [Ok(open.clone()), Ok(open.clone()), Ok(open.clone())]),
            (closed_id, [DENIED, DENIED, DENIED]),
            (open.to_str().unwrap(), [Ok(open.clone()), Ok(open.clone()), Ok(open.clone())]),
            (closed.to_str().unwrap(), [DENIED, DENIED, DENIED]),
            (gone.to_str().unwrap(), [MISSING, MISSING, MISSING]),
            ("outage-1", [MISSING, NOT_SEARCHED, DENIED]),
            ("outage-1/", [MISSING, DENIED, DENIED]),
            ("./outage-1", [MISSING, DENIED, DENIED]),
            ("folder/outage-1", [MISSING, DENIED, DENIED]),
            ("src", [here("src"), NOT_SEARCHED, DENIED]),
            ("src/", [here("src/"), DENIED, DENIED]),
            ("./src", [here("./src"), DENIED, DENIED]),
            ("src/analysis_tests", [here("src/analysis_tests"), DENIED, DENIED]),
            // Never under the data folder (task 0608).
            ("", [MISSING, MISSING, MISSING]),
            (".", [here("."), DENIED, DENIED]),
            ("./", [here("./"), DENIED, DENIED]),
            ("./.", [here("./."), DENIED, DENIED]),
            ("..", [here(".."), DENIED, DENIED]),
            ("src/..", [here("src/.."), DENIED, DENIED]),
            ("x/..", [MISSING, DENIED, DENIED]),
            ("../lw-0608", [MISSING, DENIED, DENIED]),
            (&open_up, [MISSING, DENIED, DENIED]),
        ];
        let mut wrong = Vec::new();
        for (name, wants) in rows {
            for (here, probe, want) in [("open", USER, &wants[0]), ("closed", CLOSED_HERE, &wants[1]), ("links", LINKS_HERE, &wants[2])] {
                let got = named(&data, name, probe);
                if got != *want {
                    wrong.push(format!("{name:?} in {here}: {got:?}, not {want:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        for (name, want) in [(".", NoSession::Denied), ("..", NoSession::Denied), ("", NoSession::Missing)] {
            assert_eq!(why_none(name, CLOSED_HERE), want, "{name:?}");
        }
        // The data folder itself is closed.
        std::fs::write(data.join(CLOSED), "").unwrap();
        for name in ["", "x/..", "../lw-0608"] {
            assert_eq!(named(&data, name, USER), DENIED, "{name:?}");
        }
        for name in ["", ".", "..", "./", "./.", "x/..", "../lw-0608"] {
            assert_eq!(named(&data, name, CLOSED_HERE), DENIED, "{name:?}");
        }
        assert_eq!(named(&data, gone.to_str().unwrap(), USER), MISSING, "an absolute path is not about the data folder");
    }

    /// The real `look` sees the link, not its target.
    #[cfg(unix)]
    #[test]
    fn a_link_is_there_also_when_its_target_is_not() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(d.path().join("gone"), &link).unwrap();
        assert!((SYSTEM.look)(&link).is_ok());
        assert_eq!((SYSTEM.look)(&d.path().join("gone")).unwrap_err().kind(), ErrorKind::NotFound);
    }

    #[test]
    fn a_missing_folder_is_missing_and_a_closed_one_is_denied() {
        let data = tempfile::tempdir().unwrap();
        let gone = data.path().join("gone");
        assert_eq!(newest(&gone, USER), Err(NoSession::Missing));
        assert_eq!(newest(data.path(), USER), Err(NoSession::Missing), "no session yet");
        assert_eq!(named(data.path(), "gone", USER), Err(NoSession::Missing));
        assert_eq!(named(&gone, "x", USER), Err(NoSession::Missing));
        let dir = session(data.path(), 10, true);
        for name in [dir.to_str().unwrap(), dir.file_name().unwrap().to_str().unwrap()] {
            assert_eq!(named(data.path(), name, USER), Err(NoSession::Denied), "{name}");
            assert_eq!(named(data.path(), name, SYSTEM), Ok(dir.clone()), "{name}");
        }
        std::fs::write(data.path().join(CLOSED), "").unwrap();
        assert_eq!(newest(data.path(), USER), Err(NoSession::Denied));
        assert!(list(data.path(), USER).is_err());
    }
}

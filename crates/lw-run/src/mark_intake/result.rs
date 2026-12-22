//! What became of one request file (task 0524): the run writes `<request>.result` beside the
//! request that it took, and `linkwatch mark` waits for it. Internal to one version pair, and
//! tolerant of an older or newer peer:
//! - an older service takes the request and writes no result: [`Waited::NoResult`];
//! - an older CLI does not read the result: the run deletes it after [`limits::RESULT_KEEP`];
//! - an outcome that this version does not know is [`Outcome::Unknown`].

use super::limits::{RESULT_KEEP, RESULT_LOOK, RESULT_MAX_BYTES};
use super::open_new;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The extension of a result file. A request reader takes only `.json` files.
const EXTENSION: &str = "result";

/// What the intake did with a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The mark of this request; it is in the event list.
    Recorded { id: String },
    /// Too soon after the mark `id`: no mark of its own.
    Merged { id: String },
    /// The request failed a check, or the store did not take or write the mark; the journal says why.
    Refused,
    /// The session of the service was closed: no mark.
    NotRunning,
    /// A newer service wrote something else.
    #[serde(other)]
    Unknown,
}

/// What [`wait`] saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited {
    Result(Outcome),
    /// The request file is still there: no service took it.
    NotTaken,
    /// A service took the request and gave no result: an older version, it stopped, or its store
    /// did not say in time if the mark is written.
    NoResult,
    /// The result names the mark `id`, but the event list does not have it ([`super::listed`]).
    NotListed {
        id: String,
    },
    /// The result names the mark `id`, but the event list cannot be read: the mark can be there.
    ListNotRead {
        id: String,
    },
}

fn path_of(request: &Path) -> PathBuf {
    request.with_extension(EXTENSION)
}

/// Writes the result of `request` (atomic: a hidden temporary file, then a rename).
pub(super) fn write(request: &Path, outcome: &Outcome) -> io::Result<()> {
    let done = path_of(request);
    let name = done.file_name().unwrap_or_default().to_string_lossy();
    let tmp = done.with_file_name(format!(".{name}"));
    open_new(&tmp)?.write_all(&serde_json::to_vec(outcome).map_err(io::Error::other)?)?;
    std::fs::rename(&tmp, &done)
}

/// Deletes the results in `dir` that nobody took within [`RESULT_KEEP`].
pub(super) fn delete_old(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten().filter(|e| e.path().extension().is_some_and(|x| x == EXTENSION)) {
        let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a >= RESULT_KEEP) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Waits at most `limit` for the result of `request`, and deletes it.
pub fn wait(request: &Path, limit: Duration) -> Waited {
    wait_with(request, limit, || std::thread::sleep(RESULT_LOOK))
}

/// [`wait`] with the `pause` between two looks (a test acts as the service in it).
fn wait_with(request: &Path, limit: Duration, mut pause: impl FnMut()) -> Waited {
    let start = Instant::now();
    loop {
        // Before the look for a result: a request that is gone here has its result now or never.
        let late = start.elapsed() >= limit;
        let there = request.exists();
        if let Some(outcome) = take(&path_of(request)) {
            return Waited::Result(outcome);
        }
        if late {
            return if there { Waited::NotTaken } else { Waited::NoResult };
        }
        pause();
    }
}

/// The result file at `path`, deleted after the read; None: not there. The text goes to the
/// terminal of root, so an id that is no mark id is [`Outcome::Unknown`].
fn take(path: &Path) -> Option<Outcome> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let bytes = if meta.is_file() && meta.len() <= RESULT_MAX_BYTES { std::fs::read(path).ok() } else { None };
    let _ = std::fs::remove_file(path);
    let outcome = bytes.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Outcome::Unknown);
    Some(match &outcome {
        Outcome::Recorded { id } | Outcome::Merged { id } if !is_mark_id(id) => Outcome::Unknown,
        _ => outcome,
    })
}

fn is_mark_id(id: &str) -> bool {
    id.starts_with("m-") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(dir: &Path) -> PathBuf {
        let path = dir.join("20260301T120000Z-1.json");
        std::fs::write(&path, "{}").unwrap();
        path
    }

    /// The states of the two files, and what the CLI may say about them.
    #[test]
    fn only_a_result_file_gives_a_result() {
        let dir = tempfile::tempdir().unwrap();
        let req = request(dir.path());
        assert_eq!(wait(&req, Duration::ZERO), Waited::NotTaken, "the service does not run");
        std::fs::remove_file(&req).unwrap();
        assert_eq!(wait(&req, Duration::ZERO), Waited::NoResult, "an older service, or it stopped after it took the request");
        let id = "m-20260301T120000Z-00ff".to_string();
        for outcome in [Outcome::Recorded { id: id.clone() }, Outcome::Merged { id }, Outcome::Refused, Outcome::NotRunning] {
            write(&req, &outcome).unwrap();
            assert_eq!(wait(&req, Duration::ZERO), Waited::Result(outcome));
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "the result is deleted");
        }
    }

    /// The service takes the request first and writes the result later: the CLI waits for it.
    #[test]
    fn a_result_that_comes_after_the_request_is_gone_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let req = request(dir.path());
        let outcome = Outcome::Recorded { id: "m-20260301T120000Z-00ff".into() };
        let mut looks = 0;
        let waited = wait_with(&req, Duration::from_secs(60), || {
            looks += 1;
            match looks {
                1 => std::fs::remove_file(&req).unwrap(),
                3 => write(&req, &outcome).unwrap(),
                _ => {}
            }
        });
        assert_eq!((waited, looks), (Waited::Result(outcome), 3));
    }

    /// A newer service, a broken file, and an id with terminal control characters claim nothing.
    #[test]
    fn a_result_that_this_version_does_not_know_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let req = dir.path().join("a.json");
        let rows = [
            r#"{"outcome":"split","ids":["m-1","m-2"]}"#,
            "",
            r#"{"outcome":"recorded"}"#,
            r#"{"outcome":"recorded","id":"m-1\u001b[2J"}"#,
        ];
        for text in rows {
            std::fs::write(path_of(&req), text).unwrap();
            assert_eq!(wait(&req, Duration::ZERO), Waited::Result(Outcome::Unknown), "{text}");
        }
    }

    /// An older CLI leaves the result: the run deletes an old one, and never a new one or a request.
    #[test]
    fn a_result_that_nobody_took_is_deleted_later() {
        let dir = tempfile::tempdir().unwrap();
        let req = request(dir.path());
        write(&req, &Outcome::Refused).unwrap();
        delete_old(dir.path());
        assert!(path_of(&req).exists(), "a CLI still waits for it");
        for p in [&req, &path_of(&req)] {
            std::fs::File::options().write(true).open(p).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
        }
        delete_old(dir.path());
        assert!(!path_of(&req).exists() && req.exists());
    }
}

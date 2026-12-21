//! `linkwatch mark [--note TEXT] [--ago SECONDS]`: a person's mark "bad now" (task 0428,
//! docs/design/canary-mark-and-stats.md §1.1). The command checks the input with the one model
//! rule and writes one request file to `<data_dir>/marks/in`; the running service takes it within
//! 5 s (`lw_run::mark_intake`). It holds no rule and never writes a session file.

use lw_model::{MarkRefusal, check_mark_input, mark_limits};
use lw_run::mark_intake::{web_request, write_request};
use lw_store::session_id::WHICH_DATA_DIR;
use std::io::{self, Write};
use std::path::Path;

/// The flags of the command.
pub(crate) struct Opts {
    pub(crate) note: Option<String>,
    pub(crate) ago_s: u32,
}

/// The command with the data dir of the config; `Ok(false)` is exit code 1.
pub(crate) fn main(data_dir: &Path, o: Opts) -> anyhow::Result<bool> {
    let (stdout, stderr) = (io::stdout(), io::stderr());
    Ok(run(data_dir, o, chrono::Utc::now(), &mut stdout.lock(), &mut stderr.lock()))
}

fn refusal_text(r: &MarkRefusal) -> String {
    match r {
        MarkRefusal::NoteTooLong => format!("the note is longer than {} characters", mark_limits::MARK_NOTE_MAX_CHARS),
        MarkRefusal::AgoTooLarge => format!("--ago is more than {} seconds", mark_limits::MARK_MAX_AGO_S),
        MarkRefusal::NewerVersion => "newer request format".to_owned(),
        MarkRefusal::TooSoon(id) => format!("one mark per {} s; the mark {id} is it", mark_limits::MARK_MIN_GAP_S),
    }
}

pub(crate) fn run(data_dir: &Path, o: Opts, now: chrono::DateTime<chrono::Utc>, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let note = match check_mark_input(o.note.as_deref(), o.ago_s) {
        Ok(n) => n,
        Err(r) => {
            let _ = writeln!(err, "error: {}", refusal_text(&r));
            return false;
        }
    };
    match write_request(data_dir, &web_request(note, o.ago_s, now)) {
        Ok(_) => {
            let _ = writeln!(out, "mark sent: linkwatch records it within 5 s while it runs.");
            true
        }
        Err(e) => {
            let _ = writeln!(err, "error: {}", failure_text(&e));
            false
        }
    }
}

/// The error text of a request file that was not written. It never holds the data dir path.
fn failure_text(e: &io::Error) -> String {
    let text = match e.kind() {
        io::ErrorKind::NotFound => "linkwatch has not run yet with this data dir".to_owned(),
        io::ErrorKind::PermissionDenied => "no write access to the mark folder: run with sudo, or as user linkwatch".to_owned(),
        _ => format!("cannot write the mark: {e}"),
    };
    format!("{text} ({WHICH_DATA_DIR})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn go(data: &Path, note: Option<&str>, ago_s: u32) -> (bool, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
        let ok = run(data, Opts { note: note.map(Into::into), ago_s }, now, &mut out, &mut err);
        (ok, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }

    fn files(data: &Path) -> Vec<String> {
        let dir = lw_run::mark_intake::in_dir(data);
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
        v.sort();
        v
    }

    /// Review 0428 r1 f5: the mark folder has mode 0750 (the group cannot write), so the advice
    /// names only the ways that can write: sudo, or user `linkwatch`.
    #[test]
    fn the_advice_for_no_write_access_names_only_ways_that_can_write() {
        use lw_run::mark_intake::limits::DIR_MODE;
        assert_eq!(DIR_MODE & 0o020, 0, "the group of the mark folder has no write access");
        let text = failure_text(&io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(text.contains("run with sudo, or as user linkwatch"), "{text}");
        assert!(!text.contains("group"), "{text}");
    }

    /// Task 0578: each error names the setting of the data dir, never its path. The data dirs:
    /// missing, missing and relative, and one where the mark folder is a file.
    #[test]
    fn no_error_shows_the_data_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("private-data");
        let broken = tmp.path().join("broken");
        std::fs::create_dir_all(broken.join("marks")).unwrap();
        std::fs::write(lw_run::mark_intake::in_dir(&broken), "").unwrap();
        for data in [missing.as_path(), Path::new("private-relative"), broken.as_path()] {
            let (ok, _, err) = go(data, None, 0);
            assert!(!ok && err.contains(WHICH_DATA_DIR), "{err}");
            assert!(!err.contains(data.to_str().unwrap()), "{err}");
        }
        for kind in [io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied, io::ErrorKind::StorageFull] {
            let text = failure_text(&io::Error::from(kind));
            assert!(text.contains(WHICH_DATA_DIR), "{text}");
        }
    }

    #[test]
    fn a_mark_writes_one_request_and_a_refused_input_writes_none() {
        let data = tempfile::tempdir().unwrap();
        let (ok, _, err) = go(data.path(), Some("froze"), 0);
        assert!(!ok && err.contains("has not run yet"), "{err}");
        std::fs::create_dir_all(lw_run::mark_intake::in_dir(data.path())).unwrap();

        let (ok, _, err) = go(data.path(), Some(&"x".repeat(201)), 0);
        assert!(!ok && err.contains("longer than 200"), "{err}");
        let (ok, _, err) = go(data.path(), None, 3601);
        assert!(!ok && err.contains("more than 3600"), "{err}");
        assert!(files(data.path()).is_empty(), "a refused input writes no file");

        let (ok, out, err) = go(data.path(), Some("  call froze\n"), 120);
        assert!(ok, "{err}");
        assert!(out.contains("within 5 s"), "{out}");
        let [req] = &files(data.path())[..] else { panic!("one request file") };
        let v: serde_json::Value = serde_json::from_str(req).unwrap();
        assert_eq!((v["note"].as_str(), v["ago_s"].as_u64(), v["v"].as_u64()), (Some("call froze"), Some(120), Some(1)));
    }
}

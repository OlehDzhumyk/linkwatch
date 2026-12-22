//! `linkwatch mark [--note TEXT] [--ago SECONDS]`: a person's mark "bad now" (task 0428,
//! docs/design/canary-mark-and-stats.md §1.1). The command checks the input with the one model
//! rule, writes one request file to `<data_dir>/marks/in` and waits until the running service says
//! what became of it (`lw_run::mark_intake::result`, task 0524). Then it looks for the mark in the
//! event list (`lw_run::mark_intake::listed`, task 0607). It holds no rule and never writes a
//! session file.

use chrono::{DateTime, NaiveDateTime, TimeDelta, Utc};
use lw_model::{MarkRefusal, check_mark_input, mark_limits};
use lw_run::mark_intake::limits::RESULT_WAIT;
use lw_run::mark_intake::result::{Outcome, Waited};
use lw_run::mark_intake::{listed, web_request, write_request};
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
    let wait = |request: &Path| listed::wait(data_dir, request, RESULT_WAIT);
    Ok(run(data_dir, o, Utc::now(), &wait, &mut stdout.lock(), &mut stderr.lock()))
}

fn refusal_text(r: &MarkRefusal) -> String {
    match r {
        MarkRefusal::NoteTooLong => format!("the note is longer than {} characters", mark_limits::MARK_NOTE_MAX_CHARS),
        MarkRefusal::AgoTooLarge => format!("--ago is more than {} seconds", mark_limits::MARK_MAX_AGO_S),
        MarkRefusal::NewerVersion => "newer request format".to_owned(),
        MarkRefusal::TooSoon(id) => format!("one mark per {} s; the mark {id} is it", mark_limits::MARK_MIN_GAP_S),
    }
}

/// `wait` gives what became of the request file (tests give the service too).
fn run(data_dir: &Path, o: Opts, now: DateTime<Utc>, wait: &dyn Fn(&Path) -> Waited, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let note = match check_mark_input(o.note.as_deref(), o.ago_s) {
        Ok(n) => n,
        Err(r) => {
            let _ = writeln!(err, "error: {}", refusal_text(&r));
            return false;
        }
    };
    let has_note = note.is_some();
    let moment = now - TimeDelta::seconds(i64::from(o.ago_s));
    let said = match write_request(data_dir, &web_request(note, o.ago_s, now)) {
        Ok(request) => waited_text(&wait(&request), has_note, moment),
        Err(e) => Err(failure_text(&e)),
    };
    match said {
        Ok(text) => {
            let _ = writeln!(out, "{text}");
            true
        }
        Err(text) => {
            let _ = writeln!(err, "error: {text}");
            false
        }
    }
}

/// True when the time in the mark id proves that the mark is less than `MARK_MIN_GAP_S` from
/// `moment`. An id has whole seconds (`lw_model::mark_id`), so both are compared as whole seconds:
/// a difference of 9 is then always less than 10 s. A pair 9 to 10 s apart can give false. An id
/// that does not parse proves nothing.
fn holds(id: &str, moment: DateTime<Utc>) -> bool {
    let stamp = id.strip_prefix("m-").and_then(|r| r.split_once('-')).map(|(stamp, _)| stamp);
    stamp
        .and_then(|s| NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%SZ").ok())
        .is_some_and(|at| (moment.timestamp() - at.and_utc().timestamp()).abs() < mark_limits::MARK_MIN_GAP_S)
}

/// For an answer that can be a mark all the same.
const LOOK_FIRST: &str = "The mark can be there: look at the marks in the report before you make a second one";

/// What the person reads: `Ok` when a mark holds the `moment` that the person means. A merged
/// request has no mark of its own, and the service merges by the time of the two requests. So the
/// other mark can be for another moment (`--ago` of either request): [`holds`] tells. The words
/// "sent" and "recorded" are only for a mark that the service made.
fn waited_text(w: &Waited, has_note: bool, moment: DateTime<Utc>) -> Result<String, String> {
    match w {
        Waited::Result(Outcome::Recorded { id }) => Ok(format!("mark recorded: {id}")),
        Waited::Result(Outcome::Merged { id }) if !holds(id, moment) => Err(format!(
            "no mark was made for that time: too soon after mark {id}. Run the command again in {} s",
            mark_limits::MARK_MIN_GAP_S
        )),
        Waited::Result(Outcome::Merged { id }) => {
            let note = if has_note { " The note of this request is not kept." } else { "" };
            Ok(format!("merged with mark {id}: too soon after it, one mark per {} s.{note}", mark_limits::MARK_MIN_GAP_S))
        }
        Waited::Result(Outcome::Refused) => {
            Err("linkwatch refused the request, no mark was made. The reason: journalctl -u linkwatch | grep mark".into())
        }
        Waited::Result(Outcome::NotRunning) => {
            Err("linkwatch is stopping, no mark was made. Run the command again when the service runs".into())
        }
        Waited::NotListed { id } => Err(format!(
            "the service answered with mark {id}, but the event list does not have it. The reason: journalctl -u linkwatch. After an \
             update: sudo systemctl restart linkwatch"
        )),
        Waited::ListNotRead { id } => Err(format!(
            "the service answered with mark {id}, but this command cannot read the whole event list to check it. \
             {LOOK_FIRST}. Run the command with sudo, or as user linkwatch"
        )),
        Waited::NotTaken => Err("linkwatch is not running, or it is still starting: no mark yet. The request waits, and the service \
                                 takes it at its next start: sudo systemctl start linkwatch"
            .into()),
        Waited::NoResult | Waited::Result(Outcome::Unknown) => Err(format!(
            "linkwatch took the request but did not say if it made a mark: the service stopped, the disk is too slow, or \
                 it is another version than this command. {LOOK_FIRST}. After an update: sudo systemctl restart linkwatch"
        )),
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
mod store_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use lw_run::mark_intake::{Desk, result, take_requests};

    /// The command at 12:00:00 + `at_s`; `service` acts on the request dir while the command waits.
    fn go_with(data: &Path, note: Option<&str>, ago_s: u32, at_s: u32, service: &dyn Fn(&Path)) -> (bool, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let now = chrono::Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, at_s).unwrap();
        let wait = |request: &Path| {
            service(request.parent().unwrap());
            result::wait(request, std::time::Duration::ZERO)
        };
        let ok = run(data, Opts { note: note.map(Into::into), ago_s }, now, &wait, &mut out, &mut err);
        (ok, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    }

    /// The command while no service runs.
    fn go(data: &Path, note: Option<&str>, ago_s: u32) -> (bool, String, String) {
        go_with(data, note, ago_s, 0, &|_| {})
    }

    /// A data dir that a service has used.
    fn used_data() -> tempfile::TempDir {
        let data = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(lw_run::mark_intake::in_dir(data.path())).unwrap();
        data
    }

    fn claims_a_mark(text: &str) -> bool {
        text.contains("sent") || text.contains("recorded")
    }

    /// Task 0524: the real intake of the service answers. The second request comes 9 s after the
    /// first, so the service refuses it: the text names the mark that holds the moment.
    #[test]
    fn mark_says_recorded_only_for_a_mark_that_the_service_made() {
        let data = used_data();
        let desk = Desk::new();
        desk.open(std::sync::Arc::new(|_| true));
        let serve = |dir: &Path| take_requests(dir, &desk);
        let (ok, out, err) = go_with(data.path(), None, 0, 0, &serve);
        assert!(ok, "{err}");
        let id = out.trim().strip_prefix("mark recorded: ").unwrap_or_else(|| panic!("{out}")).to_owned();
        assert!(id.starts_with("m-20260301T120000Z-"), "{id}");

        let (ok, out, err) = go_with(data.path(), Some("again"), 0, 9, &serve);
        assert!(ok, "{err}");
        assert!(out.contains(&format!("merged with mark {id}")) && out.contains("note of this request is not kept"), "{out}");
        assert!(!claims_a_mark(&out), "{out}");

        // Half an hour ago is another moment: the first mark does not hold it.
        let (ok, out, err) = go_with(data.path(), None, 1800, 9, &serve);
        assert!(!ok && out.is_empty(), "{out}");
        assert!(err.contains(&format!("no mark was made for that time: too soon after mark {id}")), "{err}");
        assert!(!claims_a_mark(&err), "{err}");

        desk.close();
        let (ok, out, err) = go_with(data.path(), None, 0, 30, &serve);
        assert!(!ok && out.is_empty() && err.contains("is stopping, no mark was made"), "{out}{err}");
        assert!(!claims_a_mark(&err), "{err}");
        assert!(files(data.path()).is_empty(), "no request and no result is left");
    }

    /// Task 0604: exit 0 of a merged request only when the other mark holds the asked moment. Each
    /// row is two commands, and the real intake merges the second. A row is (`--ago`, second) of
    /// each command. The rows of 9, 10 and 11 s have the asked moment after and before the mark.
    /// In the last two rows the clock steps back between the commands.
    #[test]
    fn a_merged_mark_is_a_success_only_when_the_other_mark_holds_the_moment() {
        type Command = (u32, u32);
        let rows: [(Command, Command, bool); 14] = [
            ((1800, 0), (0, 7), false),
            ((0, 0), (1800, 7), false),
            ((30, 0), (30, 3), true),
            ((0, 0), (0, 9), true),
            ((0, 0), (5, 3), true),
            // The moment of the second command: 9, 10 and 11 s after the mark, then before it.
            ((4, 0), (0, 5), true),
            ((5, 0), (0, 5), false),
            ((6, 0), (0, 5), false),
            ((0, 0), (14, 5), true),
            ((0, 0), (15, 5), false),
            ((0, 0), (16, 5), false),
            ((0, 5), (3, 5), true),
            ((0, 9), (0, 2), true),
            ((0, 9), (3, 2), false),
        ];
        for (first, second, holds) in rows {
            let data = used_data();
            let desk = Desk::new();
            desk.open(std::sync::Arc::new(|_| true));
            let serve = |dir: &Path| take_requests(dir, &desk);
            let (ok, out, err) = go_with(data.path(), None, first.0, first.1, &serve);
            assert!(ok, "{err}");
            let id = out.trim().strip_prefix("mark recorded: ").unwrap().to_owned();
            let (ok, out, err) = go_with(data.path(), None, second.0, second.1, &serve);
            assert_eq!(ok, holds, "{first:?} {second:?}: {out}{err}");
            let want = if holds { "merged with mark" } else { "no mark was made for that time: too soon after mark" };
            assert!(format!("{out}{err}").contains(&format!("{want} {id}")), "{first:?} {second:?}: {out}{err}");
            assert_eq!((out.is_empty(), err.is_empty()), (!holds, holds), "{out}{err}");
        }
    }

    /// Task 0604: the id has whole seconds, so the mark can be up to 1 s later than its id says. The
    /// answer is yes only when the real difference is less than the limit. An id with no time in it
    /// says nothing.
    #[test]
    fn a_mark_holds_a_moment_only_when_its_id_proves_it() {
        let at = |ms: i64| chrono::Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 20).unwrap() + chrono::TimeDelta::milliseconds(ms);
        let id = lw_model::mark_id(at(0), 0xff);
        for (ms, want) in [(9_999, true), (10_000, false), (-9_000, true), (-9_001, false), (0, true)] {
            assert_eq!(holds(&id, at(ms)), want, "{ms}");
        }
        for id in ["", "m-", "m-1", "m-20260301-00ff", "m-20260301T120020Z", "m-20261301T120020Z-00ff", "20260301T120020Z-00ff"] {
            assert!(!holds(id, at(0)), "{id}");
            let merged = Waited::Result(Outcome::Merged { id: id.into() });
            assert!(waited_text(&merged, false, at(0)).is_err(), "{id}");
        }
    }

    /// Hard cases of task 0524: no service, a service that takes the request and says nothing (an
    /// older one, or it stopped), and a file that the service cannot read. None claims a mark.
    #[test]
    fn mark_without_a_result_claims_no_mark_and_fails() {
        let empty = |dir: &Path| std::fs::read_dir(dir).unwrap().for_each(|e| std::fs::remove_file(e.unwrap().path()).unwrap());
        let broken = |dir: &Path| {
            std::fs::read_dir(dir).unwrap().for_each(|e| std::fs::write(e.unwrap().path(), "{").unwrap());
            take_requests(dir, &Desk::new());
        };
        type Service<'a> = &'a dyn Fn(&Path);
        let rows: [(Service<'_>, &str, usize); 3] = [
            (&|_| {}, "is not running", 1),
            (&empty, "look at the marks in the report before you make a second one", 0),
            (&broken, "refused the request", 0),
        ];
        for (service, want, left) in rows {
            let data = used_data();
            let (ok, out, err) = go_with(data.path(), None, 0, 0, service);
            assert!(!ok && out.is_empty() && err.contains(want), "{want}: {out}{err}");
            assert!(!claims_a_mark(&err), "{err}");
            assert_eq!(files(data.path()).len(), left, "{want}: the requests that wait for the next start");
        }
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
        let data = used_data();

        let (ok, _, err) = go(data.path(), Some(&"x".repeat(201)), 0);
        assert!(!ok && err.contains("longer than 200"), "{err}");
        let (ok, _, err) = go(data.path(), None, 3601);
        assert!(!ok && err.contains("more than 3600"), "{err}");
        assert!(files(data.path()).is_empty(), "a refused input writes no file");

        go(data.path(), Some("  call froze\n"), 120);
        let [req] = &files(data.path())[..] else { panic!("one request file") };
        let v: serde_json::Value = serde_json::from_str(req).unwrap();
        assert_eq!((v["note"].as_str(), v["ago_s"].as_u64(), v["v"].as_u64()), (Some("call froze"), Some(120), Some(1)));
    }
}

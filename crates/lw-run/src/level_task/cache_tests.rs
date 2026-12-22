//! Task 0487 (quality review should 3): `GET /api/level` keeps the last level event of the session
//! and reads the events stream again only when an event file changed. The cases of the brief: no
//! level event yet, a restart of the run, two level events in one second, a deep window that
//! ends by time.

use super::*;
use chrono::{DateTime, TimeZone, Utc};
use std::io::Write;

fn at(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).single().unwrap_or_default() + chrono::TimeDelta::seconds(s)
}

fn level(level: EvidenceLevel, until: Option<DateTime<Utc>>, why: LevelWhy) -> EventKind {
    EventKind::EvidenceLevel(EvidenceLevelEvent { level, configured: EvidenceLevel::Basic, until, why, not_met: vec![] })
}

fn note(text: &str) -> EventKind {
    EventKind::Note { text: text.into() }
}

/// One event line of run `run` at second `s`, with its line end.
fn line(run: &str, seq: u64, s: i64, ev: EventKind) -> String {
    let env = Envelope { v: 1, run: run.into(), seq, ts: at(s), mono_ns: 0, rec: Record::Event(ev) };
    format!("{}\n", serde_json::to_string(&env).unwrap())
}

/// Appends one event line of run `run` at second `s` to the events file of the day of `day`.
fn append(dir: &Path, day: &str, run: &str, seq: u64, s: i64, ev: EventKind) {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("events-{day}.jsonl"))).unwrap();
    f.write_all(line(run, seq, s, ev).as_bytes()).unwrap();
}

fn level_of(cache: &mut LevelCache, dir: &Path) -> Option<(EvidenceLevel, LevelWhy)> {
    cache.last(dir).map(|e| (e.level, e.why))
}

#[test]
fn a_second_request_reads_no_event_line_and_a_new_line_shows_at_the_next() {
    let d = tempfile::tempdir().unwrap();
    let mut cache = LevelCache::default();
    append(d.path(), "20260301", "r1", 1, 0, note("start"));
    assert_eq!(level_of(&mut cache, d.path()), None, "no level event yet");
    append(d.path(), "20260301", "r1", 2, 1, level(EvidenceLevel::Basic, None, LevelWhy::Start));
    for s in 2..50 {
        append(d.path(), "20260301", "r1", s as u64 + 1, s, note("x"));
    }
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::Start)), "the first level event shows");
    let first = cache.lines_read();
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::Start)));
    assert_eq!(cache.lines_read(), first, "the second request reads no line");

    let until = at(100);
    append(d.path(), "20260301", "r1", 60, 60, level(EvidenceLevel::Deep, Some(until), LevelWhy::RuntimeSet));
    append(d.path(), "20260301", "r1", 61, 60, level(EvidenceLevel::Basic, None, LevelWhy::RuntimeOff));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::RuntimeOff)), "two events in one second: the last");
    append(d.path(), "20260301", "r1", 62, 70, level(EvidenceLevel::Deep, Some(until), LevelWhy::RuntimeSet));
    assert_eq!(cache.last(d.path()).and_then(|e| e.until), Some(until), "deep with its end");
    append(d.path(), "20260301", "r1", 63, 100, level(EvidenceLevel::Basic, None, LevelWhy::RuntimeEnd));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::RuntimeEnd)), "deep ends by time");
    append(d.path(), "20260301", "r2", 1, 120, level(EvidenceLevel::Diagnose, None, LevelWhy::Start));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Diagnose, LevelWhy::Start)), "the start event of a restarted run");
}

/// A long session: a request reads only the newest day while the older day files stay as they are.
#[test]
fn a_request_reads_only_the_newest_day_while_the_older_days_stay() {
    let d = tempfile::tempdir().unwrap();
    let mut cache = LevelCache::default();
    append(d.path(), "20260301", "r1", 1, 0, level(EvidenceLevel::Diagnose, None, LevelWhy::Start));
    for s in 1..200 {
        append(d.path(), "20260301", "r1", s as u64 + 1, s, note("old day"));
    }
    append(d.path(), "20260302", "r1", 300, 86_400, note("new day"));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Diagnose, LevelWhy::Start)), "the event of an older day");
    let first = cache.lines_read();
    append(d.path(), "20260302", "r1", 301, 86_401, note("new day"));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Diagnose, LevelWhy::Start)));
    assert_eq!(cache.lines_read() - first, 2, "only the 2 lines of the newest day");
    append(d.path(), "20260302", "r1", 302, 86_402, level(EvidenceLevel::Basic, None, LevelWhy::Config));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::Config)), "a new event of the newest day wins");
}

/// Another session dir (a restart that opens a new session) has its own event.
#[test]
fn another_session_dir_has_its_own_event() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    append(a.path(), "20260301", "r1", 1, 0, level(EvidenceLevel::Deep, Some(at(60)), LevelWhy::Start));
    append(b.path(), "20260301", "r2", 1, 0, level(EvidenceLevel::Basic, None, LevelWhy::Start));
    assert_eq!(last_level_event_kept(a.path()).map(|e| e.level), Some(EvidenceLevel::Deep));
    assert_eq!(last_level_event_kept(b.path()).map(|e| e.level), Some(EvidenceLevel::Basic));
    let read = level_lines_read(a.path());
    assert_eq!(last_level_event_kept(a.path()).map(|e| e.level), Some(EvidenceLevel::Deep));
    assert_eq!(level_lines_read(a.path()), read, "the entry of a is kept while b is asked");
}

/// Review f4: an events file replaced by another file of the same size and the same change time
/// (a restore with `cp -p` or `rsync -t`): the event of the new file shows (another inode).
/// Unix: without an inode the key cannot tell the two files apart.
#[cfg(unix)]
#[test]
fn a_replaced_file_of_the_same_size_and_time_shows_its_event() {
    use std::os::unix::fs::MetadataExt;
    let d = tempfile::tempdir().unwrap();
    let mut cache = LevelCache::default();
    let path = d.path().join("events-20260301.jsonl");
    append(d.path(), "20260301", "r1", 1, 0, level(EvidenceLevel::Basic, None, LevelWhy::Start));
    append(d.path(), "20260301", "r1", 2, 1, note(""));
    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Basic, LevelWhy::Start)));
    let old = std::fs::metadata(&path).unwrap();

    let first = line("r1", 1, 0, level(EvidenceLevel::Deep, None, LevelWhy::Start));
    let pad = old.len() as usize - first.len() - line("r1", 2, 1, note("")).len();
    let new_path = d.path().join("restore.tmp");
    std::fs::write(&new_path, first + &line("r1", 2, 1, note(&"x".repeat(pad)))).unwrap();
    std::fs::File::options().write(true).open(&new_path).unwrap().set_modified(old.modified().unwrap()).unwrap();
    std::fs::rename(&new_path, &path).unwrap();
    let new = std::fs::metadata(&path).unwrap();
    assert_eq!((new.len(), new.modified().ok()), (old.len(), old.modified().ok()), "the same size and change time");
    assert_ne!(new.ino(), old.ino(), "another file");

    assert_eq!(level_of(&mut cache, d.path()), Some((EvidenceLevel::Deep, LevelWhy::Start)), "the event of the new file");
}

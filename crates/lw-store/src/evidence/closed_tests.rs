//! Task 0610: the `pending` entries that a split, a kill or a full disk left in closed sessions.

use super::super::jobs::{OpenSession, finish_bundles, has_job, hold_for_test, turn};
use super::super::redact_tests::{outage, planted_session, t0};
use super::super::{READ_DIR, Trigger, add_pending_for_test, files, index, make_dirs, process};
use super::*;
use crate::model::{EvidenceEntry, EvidenceKind, EvidenceLive, EvidenceRead, NotWrittenReason};
use chrono::{DateTime, TimeDelta, Utc};
use std::time::Duration;

/// A bundle takes some milliseconds; a slow host gets more.
const PATIENCE: Duration = Duration::from_secs(30);
/// A wait that must end with work left: a slow host cannot make it fail.
const MOMENT: Duration = Duration::from_millis(200);
/// Shortly after the window of [`left`].
const SOON: TimeDelta = TimeDelta::minutes(10);

struct At(DateTime<Utc>);

impl crate::Clock for At {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

/// The name of the session that started `n` minutes after 12:00.
fn name(n: usize) -> String {
    format!("20260301T{:02}{:02}00Z", 12 + n / 60, n % 60)
}

/// A closed session with one `pending` entry.
fn left(data_dir: &Path, name: &str) -> PathBuf {
    let dir = data_dir.join(name);
    add_pending_for_test(&dir, &outage(t0(), 10));
    dir
}

fn entry(dir: &Path) -> EvidenceEntry {
    let [e] = &index::read(dir).unwrap().entries[..] else { panic!("one entry") };
    e.clone()
}

fn state(dir: &Path) -> (EvidenceStatus, Option<NotWrittenReason>) {
    let e = entry(dir);
    (e.status, e.reason)
}

const WRITTEN: (EvidenceStatus, Option<NotWrittenReason>) = (EvidenceStatus::Written, None);
const PENDING: (EvidenceStatus, Option<NotWrittenReason>) = (EvidenceStatus::Pending, None);

fn pass_at(data_dir: &Path, first: usize, now: DateTime<Utc>, disk_mode: bool) -> usize {
    pass(data_dir, first, Job::start(data_dir), &At(now), disk_mode)
}

fn next_pass(data_dir: &Path) {
    assert_eq!(pass_at(data_dir, 0, t0() + SOON, false), 0);
}

/// No entry stays `pending` for ever: it ends with a bundle that has the lines of the session, or
/// with a reason.
#[test]
fn each_entry_that_a_closed_session_left_ends() {
    let failed = |r| (EvidenceStatus::NotWritten, Some(r));
    for (after, disk_mode, want) in [
        (SOON, false, WRITTEN),
        (SOON, true, failed(NotWrittenReason::DiskMode)),
        (TimeDelta::hours(2), false, failed(NotWrittenReason::Failed)),
    ] {
        let d = tempfile::tempdir().unwrap();
        let dir = planted_session(d.path(), &name(0));
        left(d.path(), &name(0));
        pass_at(d.path(), 0, t0() + after, disk_mode);
        assert_eq!(state(&dir), want, "{after}, low disk: {disk_mode}");
        let bundle = files::read_bundle(&dir, &entry(&dir).key).unwrap();
        match bundle {
            Some(EvidenceRead::Read(b)) => assert!(want == WRITTEN && !b.samples.is_empty()),
            other => assert!(want != WRITTEN && other.is_none(), "{after}, low disk: {disk_mode}"),
        }
    }
}

/// The start reads a bounded number of sessions, the newest first. The next passes reach the rest,
/// then the walk starts again at the newest one.
#[test]
fn two_hundred_sessions_take_four_passes_from_the_newest() {
    let d = tempfile::tempdir().unwrap();
    let other = left(d.path(), "zz-copy"); // no session name: after all the others
    let index_file = |dir: &Path| index::dir_of(dir).join(index::INDEX_FILE);
    let copy = |n| {
        let dir = d.path().join(name(n));
        make_dirs(&dir).unwrap();
        std::fs::copy(index_file(&other), index_file(&dir)).unwrap(); // no fsync, so the test is fast
        dir
    };
    let dirs: Vec<PathBuf> = (0..200).rev().map(copy).collect();
    let mut first = 0;
    for end in [50, 100, 150, 200] {
        first = pass_at(d.path(), first, t0() + SOON, false);
        assert_eq!(first, end, "the start of the next pass");
        let done = dirs.iter().take_while(|dir| state(dir) == WRITTEN).count();
        let waits = dirs.iter().filter(|dir| state(dir) == PENDING).count();
        assert_eq!((done, waits), (end, 200 - end));
    }
    assert_eq!(state(&other), PENDING);
    assert_eq!(pass_at(d.path(), first, t0() + SOON, false), 0);
    assert_eq!(state(&other), WRITTEN);
}

/// All files under `dir`, with their bytes.
fn files_of(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        if e.file_type().unwrap().is_dir() {
            out.extend(files_of(&e.path()));
        } else {
            out.push((e.path(), std::fs::read(e.path()).unwrap()));
        }
    }
    out.sort();
    out
}

/// A session of a newer version, with a broken index, with nothing `pending`, with no index, that a
/// store has open, or that has a job: the pass changes no file there.
#[test]
fn the_pass_leaves_the_other_sessions_alone() {
    let d = tempfile::tempdir().unwrap();
    let with_index = |n: usize, text: &str| {
        let dir = d.path().join(name(n));
        make_dirs(&dir).unwrap();
        std::fs::write(index::dir_of(&dir).join(index::INDEX_FILE), text).unwrap();
    };
    with_index(0, r#"{"v":99,"entries":[{"status":"pending"}]}"#);
    with_index(1, "not json");
    with_index(2, r#"{"v":1,"entries":[]}"#);
    process(&d.path().join(name(2)), &outage(t0(), 5), t0() + SOON, false).unwrap();
    std::fs::create_dir(d.path().join(name(3))).unwrap();
    let (open, busy) = (left(d.path(), &name(4)), left(d.path(), &name(5)));
    let running = index::dir_of(&busy).join("k.json.gz.tmp");
    std::fs::write(&running, "half").unwrap(); // the job writes this file now
    let guards = (OpenSession::new(&open), hold_for_test(&busy));

    let before = files_of(d.path());
    next_pass(d.path());
    assert_eq!(files_of(d.path()), before);
    assert!(!index::dir_of(&d.path().join(name(3))).exists(), "no folder is made");

    drop(guards);
    next_pass(d.path());
    assert_eq!([state(&open), state(&busy)], [WRITTEN; 2], "closed, and with no job");
}

/// A link in the data dir can point to the sessions of another data dir.
#[cfg(unix)]
#[test]
fn a_link_is_no_session_of_the_data_dir() {
    let (d, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = left(elsewhere.path(), &name(0));
    std::os::unix::fs::symlink(&dir, d.path().join(name(0))).unwrap();
    next_pass(d.path());
    assert_eq!(state(&dir), PENDING);
}

/// A crash came between the bundle file and the index: the file with its live part stays, and no
/// second one is written.
#[test]
fn a_complete_bundle_file_makes_its_entry_written() {
    let d = tempfile::tempdir().unwrap();
    let dir = planted_session(d.path(), &name(0));
    let live = Some(EvidenceLive { verdict: None, canary: None, network_caused: Some(true) });
    process(&dir, &Trigger { live, ..outage(t0(), 10) }, t0() + SOON, false).unwrap();
    let (written, file) = (entry(&dir), index::dir_of(&dir).join(format!("{}.json.gz", entry(&dir).key)));
    let bytes = std::fs::read(&file).unwrap();
    index::update(&dir, |i| {
        let e = &mut i.entries[0];
        (e.status, e.bytes, e.written_at) = (EvidenceStatus::Pending, None, None);
    })
    .unwrap();
    next_pass(d.path());
    assert_eq!(entry(&dir), written);
    assert!(std::fs::read(&file).unwrap() == bytes, "the same file");

    // The file of another moment under this key is not its bundle: a new one is written.
    index::update(&dir, |i| {
        let e = &mut i.entries[0];
        (e.status, e.onset) = (EvidenceStatus::Pending, t0() + TimeDelta::milliseconds(300));
    })
    .unwrap();
    next_pass(d.path());
    assert!(state(&dir) == WRITTEN && std::fs::read(&file).unwrap() != bytes);
}

/// A kill while a bundle was written: the temporary file goes. A mark in `read/` is of a command of
/// another process, which can write it now.
#[test]
fn a_temporary_file_of_a_killed_run_goes() {
    let d = tempfile::tempdir().unwrap();
    let dir = left(d.path(), &name(0));
    let evidence = index::dir_of(&dir);
    let half = [format!("{}.json.gz.tmp", entry(&dir).key), "gone.head.json.gz.tmp".into(), "index.json.tmp".into()];
    for f in &half {
        std::fs::write(evidence.join(f), "half").unwrap();
    }
    let mark = evidence.join(READ_DIR).join("k.tmp");
    std::fs::write(&mark, "").unwrap();
    next_pass(d.path());
    assert_eq!(state(&dir), WRITTEN);
    assert_eq!(half.iter().filter(|f| evidence.join(f).exists()).count(), 0);
    assert!(mark.exists());
}

/// Starts a pass on a thread of its own and waits until its sessions have their jobs.
fn pass_with_jobs(data_dir: &Path, dirs: &[PathBuf]) -> std::thread::JoinHandle<usize> {
    let (scan, d) = (Job::start(data_dir), data_dir.to_path_buf());
    let run = std::thread::spawn(move || pass(&d, 0, scan, &At(t0() + SOON), false));
    while has_job(data_dir) || !dirs.iter().all(|d| has_job(d)) {
        assert!(!run.is_finished(), "the pass ended before its builds");
        std::thread::yield_now();
    }
    run
}

/// The process builds one bundle at a time. A stop during the recovery counts each bundle that is
/// left, also of the sessions whose turn did not come.
#[test]
fn the_recovery_waits_for_its_turn_and_a_stop_counts_what_is_left() {
    let d = tempfile::tempdir().unwrap();
    let dirs = [2, 1, 0].map(|n| left(d.path(), &name(n)));
    let other_build = turn(Order::First);
    let run = pass_with_jobs(d.path(), &dirs);
    assert_eq!(finish_bundles(d.path(), MOMENT), 3, "the service stops now");
    assert_eq!(dirs.each_ref().map(|d| state(d)), [PENDING; 3]);
    drop(other_build);
    assert_eq!(finish_bundles(d.path(), PATIENCE), 0);
    run.join().unwrap();
    assert_eq!(dirs.each_ref().map(|d| state(d)), [WRITTEN; 3]);
}

/// A person deletes the folder of a session while its bundle waits.
#[test]
fn a_session_folder_that_disappears_does_not_stop_the_others() {
    let d = tempfile::tempdir().unwrap();
    let dirs = [1, 0].map(|n| left(d.path(), &name(n)));
    let other_build = turn(Order::First);
    let run = pass_with_jobs(d.path(), &dirs);
    std::fs::remove_dir_all(&dirs[0]).unwrap();
    drop(other_build);
    run.join().unwrap();
    assert!(!dirs[0].exists(), "the folder does not come back");
    assert_eq!(state(&dirs[1]), WRITTEN);
}

/// The bundles of the open session go before those of the recovery, whoever asked first.
#[test]
fn the_open_session_builds_before_the_recovery() {
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));
    let now = turn(Order::First);
    let builder = |who: Order| {
        let order = order.clone();
        std::thread::spawn(move || {
            let _turn = turn(who);
            order.lock().unwrap().push(who);
        })
    };
    let last = builder(Order::Last);
    let first = builder(Order::First);
    while super::super::jobs::first_waiting_for_test() == 0 {
        assert!(!first.is_finished(), "two builds at the same time");
        std::thread::yield_now();
    }
    drop(now);
    first.join().unwrap();
    last.join().unwrap();
    assert_eq!(*order.lock().unwrap(), [Order::First, Order::Last]);
}

/// A pass that is not over yet, or that was a moment ago, starts no second one.
#[test]
fn the_walk_has_one_pass_at_a_time() {
    let d = tempfile::tempdir().unwrap();
    let dir = left(d.path(), &name(0));
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let clock: Arc<dyn crate::Clock> = Arc::new(At(t0() + SOON));
    let mut walk = Walk::default();
    walk.tick(d.path(), &clock, rt.handle(), false);
    assert_eq!(finish_bundles(d.path(), PATIENCE), 0);
    assert_eq!(state(&dir), WRITTEN);
    let later = left(d.path(), &name(1));
    walk.tick(d.path(), &clock, rt.handle(), false);
    assert_eq!(finish_bundles(d.path(), PATIENCE), 0, "no job");
    assert_eq!(state(&later), PENDING, "it waits for the next pass");
}

/// A pass that panics does not hold the walk at the same sessions.
#[test]
fn a_pass_that_dies_gives_the_next_sessions_their_turn() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let clock: Arc<dyn crate::Clock> = Arc::new(At(t0() + SOON));
    let mut walk = Walk { running: Some(mpsc::channel().1), ..Walk::default() };
    walk.tick(d.path(), &clock, rt.handle(), false);
    assert_eq!(walk.next, CLOSED_SESSIONS_PER_PASS);
    assert_eq!(walk.running.unwrap().recv(), Ok(0), "after the last session: the newest again");
}

/// The entry has all that a bundle needs, also the end of a mark (its own moment).
#[test]
fn a_pending_mark_keeps_its_kind() {
    let d = tempfile::tempdir().unwrap();
    let dir = planted_session(d.path(), &name(0));
    add_pending_for_test(&dir, &Trigger { kind: EvidenceKind::Mark, ..outage(t0(), 0) });
    next_pass(d.path());
    let Some(EvidenceRead::Read(b)) = files::read_bundle(&dir, &entry(&dir).key).unwrap() else { panic!("a bundle") };
    assert_eq!((b.kind, b.window.end, state(&dir)), (EvidenceKind::Mark, t0(), WRITTEN));
}

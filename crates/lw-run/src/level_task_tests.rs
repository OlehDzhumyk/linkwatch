//! The evidence level of the run (task 0431): the state table of design §8 and the two rejects of
//! the brief that live in the run.

use super::*;
use crate::session_choice::same_measurement;
use chrono::{DateTime, Utc};
use config::evidence::Sources;

const H: u64 = 3600 * 1_000_000_000;

fn at(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap_or_default()
}

fn deep_text(v: u32, until: i64) -> String {
    format!(r#"{{"v":{v},"level":"deep","until":"{}","set_by":"cli","set_at":"{}"}}"#, at(until).to_rfc3339(), at(0).to_rfc3339())
}

fn io(dir: &Path, journal: bool, free: fn(&Path) -> Option<u64>) -> LevelIo {
    LevelIo { data_dir: dir.to_path_buf(), min_free_bytes: 0, free_bytes: free, opens: Box::new(move |_| journal) }
}

fn plenty(_: &Path) -> Option<u64> {
    Some(u64::MAX)
}

fn ev(level: EvidenceLevel, configured: EvidenceLevel, until: Option<DateTime<Utc>>, why: LevelWhy) -> EvidenceLevelEvent {
    EvidenceLevelEvent { level, configured, until, why, not_met: vec![] }
}

/// Reject (a): a `deep` file that ended before the start gives the configured level, one event
/// `runtime_end`, and no file.
#[test]
fn a_deep_file_that_ended_before_the_start_gives_the_configured_level_and_one_runtime_end_event() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(runtime_path(dir.path()), deep_text(1, -60)).unwrap();
    let io = io(dir.path(), true, plenty);
    let mut task = LevelTask::new(EvidenceLevel::Diagnose);
    let mut events = Vec::new();
    for s in [0, 10, 20] {
        events.extend(task.poll(&io, at(s), s as u64 * 1_000_000_000).map(|(e, _)| e));
    }
    assert_eq!(events, vec![ev(EvidenceLevel::Diagnose, EvidenceLevel::Diagnose, None, LevelWhy::RuntimeEnd)]);
    assert!(!runtime_path(dir.path()).exists(), "the run deletes the file");
}

/// Reject (c): `deep` keeps every measurement key, so the session goes on; off stays off.
#[test]
fn deep_keeps_the_measurement_keys_and_a_source_that_is_off_stays_off() {
    let base = Config::default();
    let mut off = Config::default();
    off.intervals.scan_s = 0;
    for cfg in [base, off] {
        let mut deep = cfg.clone();
        deep.intervals = SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Deep).intervals(&cfg.intervals);
        assert!(same_measurement(&config_json(&cfg), &config_json(&deep)), "deep must not split the session");
        let (b, d) = (&cfg.intervals, &deep.intervals);
        assert_eq!((d.wifi_s, d.survey_s, d.host_s), (1, 2, 5), "deep reads faster");
        assert_eq!(d.scan_s, if b.scan_s == 0 { 0 } else { 600 }, "scan_s = 0 stays 0");
    }
    let mut slow = Config::default().intervals;
    slow.host_s = 2;
    assert_eq!(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Deep).intervals(&slow).host_s, 2, "faster wins");
}

/// One read: file text, wall time (s), boot time (s), disk ok; the change; the file is deleted.
type Row<'a> = (Option<&'a str>, i64, u64, bool, Option<(EvidenceLevel, LevelWhy)>, bool);

/// Design §8 and §6: one event at the start and one per change, with its reason.
#[test]
fn each_change_of_the_level_is_one_event_with_its_reason() {
    let (b, d) = (EvidenceLevel::Basic, EvidenceLevel::Deep);
    let mut st = LevelState::new(b);
    let t1 = deep_text(1, 3600);
    let t2 = deep_text(1, 7200);
    let rows: [Row; 10] = [
        (None, 0, 0, true, Some((b, LevelWhy::Start)), false),
        (None, 10, 10, true, None, false),
        (Some(&t1), 20, 20, true, Some((d, LevelWhy::RuntimeSet)), false),
        (Some(&t1), 30, 30, true, None, false),
        // Two requests: the newer replaces the older, one event.
        (Some(&t2), 40, 40, true, Some((d, LevelWhy::RuntimeSet)), false),
        // Off by hand: the file is gone.
        (None, 50, 50, true, Some((b, LevelWhy::RuntimeOff)), false),
        (Some(&t1), 60, 60, true, Some((d, LevelWhy::RuntimeSet)), false),
        // `until` passed (a forward clock step ends it too).
        (Some(&t1), 3600, 70, true, Some((b, LevelWhy::RuntimeEnd)), true),
        (Some(&t2), 3700, 80, true, Some((d, LevelWhy::RuntimeSet)), false),
        // Free disk below the margin ends `deep` early.
        (Some(&t2), 3710, 90, false, Some((b, LevelWhy::LowDisk)), true),
    ];
    for (i, (text, now, boot_s, disk, want, delete)) in rows.into_iter().enumerate() {
        let step = st.step(text, at(now), boot_s * 1_000_000_000, disk);
        assert_eq!(step.change.map(|c| (c.level, c.why)), want, "row {i}");
        assert_eq!(step.delete, delete, "row {i}");
    }
}

/// Design §8 row 5: against a clock that steps back, `deep` ends after 72 h of CLOCK_BOOTTIME.
#[test]
fn deep_ends_after_72_hours_of_boot_time_when_the_wall_clock_steps_back() {
    let mut st = LevelState::new(EvidenceLevel::Diagnose);
    let t = deep_text(1, 3600);
    assert_eq!(st.step(Some(&t), at(0), 5 * H, true).change.map(|c| c.level), Some(EvidenceLevel::Deep));
    assert!(st.step(Some(&t), at(-100), 5 * H + 72 * H - 1, true).change.is_none());
    let end = st.step(Some(&t), at(-100), 5 * H + 72 * H, true);
    assert_eq!(end.change.map(|c| (c.level, c.why)), Some((EvidenceLevel::Diagnose, LevelWhy::RuntimeEnd)));
    assert!(end.delete);
}

/// A file of a newer version or a broken file gives the configured level, and the run deletes it.
#[test]
fn a_newer_or_broken_file_gives_the_configured_level_and_is_deleted() {
    for text in [deep_text(2, 3600), "{broken".to_string()] {
        let mut st = LevelState::new(EvidenceLevel::Basic);
        let step = st.step(Some(&text), at(0), 0, true);
        assert_eq!(step.change.map(|c| (c.level, c.why)), Some((EvidenceLevel::Basic, LevelWhy::RuntimeEnd)), "{text}");
        assert!(step.delete, "{text}");
    }
}

/// A restart during `deep` keeps it until `until` (design §5 rule 6).
#[test]
fn a_restart_during_deep_keeps_deep_until_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let f = RuntimeFile::deep(48, SetBy::Cli, at(0)).unwrap();
    write_runtime(dir.path(), &f).unwrap();
    let (ev0, sources) = LevelTask::new(EvidenceLevel::Basic).poll(&io(dir.path(), true, plenty), at(60), 0).unwrap();
    assert_eq!(ev0, ev(EvidenceLevel::Deep, EvidenceLevel::Basic, Some(at(48 * 3600)), LevelWhy::Start));
    assert!(sources.deep && !sources.journal);
    assert!(runtime_path(dir.path()).exists());
    assert!(remove_runtime(dir.path()).unwrap());
    assert!(!remove_runtime(dir.path()).unwrap());
}

/// `diagnose` without the group: the event names the journal as not met (design §8 rows 3 and 4).
#[test]
fn a_source_the_run_cannot_open_is_not_met_and_basic_tries_none() {
    let dir = tempfile::tempdir().unwrap();
    let (e, _) = LevelTask::new(EvidenceLevel::Diagnose).poll(&io(dir.path(), false, plenty), at(0), 0).unwrap();
    assert_eq!(e.not_met, vec![LevelSource::Journal]);
    let (e, _) = LevelTask::new(EvidenceLevel::Diagnose).poll(&io(dir.path(), true, plenty), at(0), 0).unwrap();
    assert_eq!(e.not_met, vec![]);
    let (e, s) = LevelTask::new(EvidenceLevel::Basic).poll(&io(dir.path(), false, plenty), at(0), 0).unwrap();
    assert_eq!((e.not_met, s.journal), (vec![], false));
    assert!(!EvidenceLevel::Basic.sources().journal, "basic starts no journal task");
}

/// The run wakes at `until`, and looks again at least every 10 s.
#[test]
fn the_run_wakes_at_the_end_of_deep() {
    let mut st = LevelState::new(EvidenceLevel::Basic);
    assert_eq!(st.wait(at(0)), Duration::from_secs(10));
    let _ = st.step(Some(&deep_text(1, 4)), at(0), 0, true);
    assert_eq!(st.wait(at(0)), Duration::from_secs(4));
}

/// Review r1 f4: the Wi-Fi and host tasks follow `deep` and its end, and the journal task starts
/// only at a level that reads the journal.
#[tokio::test]
async fn the_run_tasks_follow_deep_and_basic_starts_no_journal_task() {
    use crate::{observer::host_every, wifi_tasks::follow_level};
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let base = ctx.cfg.intervals.clone();
    let slow = (Duration::from_secs(base.host_s.max(1)), Duration::from_secs(base.wifi_s.min(base.survey_s).max(1)));
    assert!(slow.0 > Duration::from_secs(5) && slow.1 > Duration::from_secs(1), "the default is slower than deep");
    let mut iv = ctx.intervals();
    let mut poll = crate::wifi_tasks::WifiPoll::new(&iv);
    assert_eq!((host_every(&ctx), poll.base), slow);
    ctx.evidence.set(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Deep));
    follow_level(&ctx, &mut iv, &mut poll);
    assert_eq!((host_every(&ctx), poll.base, iv.scan_s), (Duration::from_secs(5), Duration::from_secs(1), 600));
    ctx.evidence.set(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Basic));
    follow_level(&ctx, &mut iv, &mut poll);
    assert_eq!((host_every(&ctx), poll.base, iv.scan_s), (slow.0, slow.1, base.scan_s), "the end of deep restores them");
    let mut cfg = Config::default();
    for (level, want) in [(EvidenceLevel::Basic, false), (EvidenceLevel::Diagnose, true)] {
        cfg.evidence.level = level;
        assert_eq!(crate::session_run::journal_wanted(&cfg), want, "{level:?}");
    }
}

/// A new request written while the run reads (here: during the disk check).
fn writes_a_new_request(dir: &Path) -> Option<u64> {
    std::fs::write(runtime_path(dir), format!("{} ", deep_text(1, 7200))).unwrap();
    Some(u64::MAX)
}

/// Review r1 f6: the run deletes only the file it read; a request written after the read stays,
/// and the next read starts it.
#[test]
fn the_run_keeps_a_request_written_after_its_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(runtime_path(dir.path()), deep_text(1, -60)).unwrap();
    let mut task = LevelTask::new(EvidenceLevel::Basic);
    let _ = task.poll(&io(dir.path(), true, writes_a_new_request), at(0), 0);
    assert!(runtime_path(dir.path()).exists(), "the new request stays");
    let (e, _) = task.poll(&io(dir.path(), true, plenty), at(10), 10).unwrap();
    assert_eq!((e.level, e.why), (EvidenceLevel::Deep, LevelWhy::RuntimeSet));
}

/// Task 0555: the runtime file that cannot be deleted is named without the data directory (a home
/// path); the full path is at DEBUG.
#[test]
fn a_runtime_file_that_cannot_be_deleted_is_named_without_its_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = runtime_path(dir.path());
    std::fs::create_dir(&path).unwrap(); // a directory: remove_file fails, also for root
    let meta = std::fs::metadata(&path).unwrap();
    let mut task = LevelTask::new(EvidenceLevel::Basic);
    // As after a read of a request that ended; the stamp is the one on the disk.
    (task.text, task.stamp) = (Some(deep_text(1, -60)), Some(Some((meta.modified().unwrap(), meta.len()))));
    let (lines, _g) = crate::log::capture::capture();
    let _ = task.poll(&io(dir.path(), true, plenty), at(0), 0);
    let shown = lines.visible();
    assert!(shown.iter().any(|l| l.contains(&format!("cannot delete {RUNTIME_FILE}: "))), "{shown:?}");
    let data_dir = dir.path().to_string_lossy();
    assert!(shown.iter().all(|l| !l.contains(data_dir.as_ref())), "{shown:?}");
    let full = path.display().to_string();
    assert!(lines.lines().iter().any(|(l, t)| *l == tracing::Level::DEBUG && t.contains(&full)), "the full path is not at DEBUG");
}

/// Review 0431 r1 f9: `deep` set during a sleep of the host loop. The host loop reads the faster
/// period at once, not after the old period (default `host_s` 10 s) ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_level_change_wakes_the_host_loop_from_its_old_period() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, stop) = crate::fs_network_facts::ctx_on(dir.path(), &["eth0"], Config::default()).await;
    assert!(ctx.cfg.intervals.host_s >= 10, "the default period is longer than the wait below");
    let mut feed = ctx.live.feed.subscribe();
    let mut host_line = async move || loop {
        if matches!(feed.recv().await.map(|e| e.rec.clone()), Ok(Record::Host(_))) {
            return;
        }
    };
    let c = ctx.clone();
    std::thread::spawn(move || drop(crate::observer::host_blocking(c)));
    tokio::time::timeout(Duration::from_secs(10), host_line()).await.expect("the first host line");
    ctx.evidence.set(SourceSet::of(EvidenceLevel::Basic, EvidenceLevel::Deep));
    let woke = tokio::time::timeout(Duration::from_secs(3), host_line()).await;
    let _ = stop.send(true);
    assert!(woke.is_ok(), "the host loop slept on in its old period");
}

/// What a run writes, at a second of [`at`]. `Stop` also writes `summary.json`, as the close does.
#[derive(Clone, Copy)]
enum Did {
    Start(i64),
    Beat(i64),
    Stop(i64),
    /// The count of lost records, which the store writes after the stop event.
    Lost(i64),
    /// The next run opens the same session.
    Again(i64),
}

/// A session of `data_dir` that starts at `first` and records `steps`.
fn session_with(data_dir: &Path, id: &str, first: i64, steps: &[Did]) {
    let mut s = store::synth::SynthSession::create(data_dir, &store::synth::meta(id, at(first)), at(first)).unwrap();
    let summary = s.dir().join(store::SUMMARY_FILE);
    for (n, step) in steps.iter().enumerate() {
        match *step {
            Did::Start(t) => {
                let start = EventKind::Start { version: "0.0.0".into(), gap_s: None, boot_id: "b".into(), prev_boot_id: None };
                s.write(at(t), vec![Record::Event(start)]);
            }
            Did::Beat(t) => s.write(at(t), vec![Record::Heartbeat { uptime_s: 1.0 }]),
            Did::Stop(t) => {
                s.write(at(t), vec![Record::Event(EventKind::Stop { reason: "signal".into() })]);
                std::fs::write(&summary, "{}").unwrap();
            }
            Did::Lost(t) => s.write(at(t), vec![Record::Event(EventKind::DroppedRecords { count: 1 })]),
            Did::Again(t) => s = s.restart(&format!("run{n}"), "synth", at(t)).unwrap().0,
        }
    }
    s.finish().unwrap();
}

/// Task 0638: a session runs when its newest run has not stopped and its heartbeat is fresh. The
/// `summary.json` of the run before a restart says nothing about the run of now.
#[test]
fn a_continued_session_runs_and_a_stopped_or_crashed_one_does_not() {
    use Did::{Again, Beat, Lost, Start, Stop};
    const DAY: i64 = 86_400;
    let rows: [(&str, &[Did], i64, bool); 11] = [
        ("the first run", &[Start(0), Beat(0)], 5, true),
        ("stopped 5 s ago", &[Start(0), Beat(0), Beat(10), Stop(12)], 17, false),
        ("stopped, a count of lost records after the stop", &[Start(0), Beat(10), Stop(12), Lost(12)], 17, false),
        ("restarted", &[Start(0), Beat(10), Stop(12), Again(15), Start(15), Beat(15), Beat(25)], 26, true),
        ("restarted, no heartbeat of the new run yet", &[Start(0), Beat(10), Stop(12), Again(13), Start(13)], 13, true),
        ("restarted, the start event was lost", &[Start(0), Beat(10), Stop(12), Again(13), Beat(23)], 24, true),
        (
            "restarted after a clock step of one day back",
            &[Start(0), Beat(10), Stop(12), Again(15 - DAY), Start(15 - DAY), Beat(15 - DAY)],
            16 - DAY,
            true,
        ),
        ("restarted and stopped", &[Start(0), Beat(10), Stop(12), Again(13), Start(13), Beat(13), Stop(15)], 16, false),
        (
            "stopped after a clock step back",
            &[Start(0), Beat(10), Stop(12), Again(-DAY), Start(-DAY), Beat(-DAY), Stop(5 - DAY)],
            9 - DAY,
            false,
        ),
        ("the first run crashed", &[Start(0), Beat(10)], 200, false),
        ("the run after a restart crashed", &[Start(0), Beat(10), Stop(12), Again(13), Start(13), Beat(13)], 200, false),
    ];
    for (name, steps, now, runs) in rows {
        let d = tempfile::tempdir().unwrap();
        session_with(d.path(), "s1", 0, steps);
        assert_eq!(live_session_dir(d.path(), at(now), 10), runs.then(|| d.path().join("s1")), "{name}");
    }
}

/// A switch of the point closes one session and opens another: only the new one runs.
#[test]
fn after_a_switch_only_the_new_session_runs() {
    let d = tempfile::tempdir().unwrap();
    session_with(d.path(), "s1", 0, &[Did::Start(0), Did::Beat(10), Did::Stop(12)]);
    session_with(d.path(), "s2", 12, &[Did::Start(12), Did::Beat(12)]);
    assert_eq!(live_session_dir(d.path(), at(14), 10), Some(d.path().join("s2")));
}

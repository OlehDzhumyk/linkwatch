//! The bundle writer and its index (ADR 0018 D1-D4): keys, the day limit, the cut, the head
//! part, crash recovery and the trigger path through the store handle.

use super::redact_tests::{gunzip, outage, planted_session, sample, t0};
use super::*;
use crate::model::{EventKind, EvidenceBundle, EvidenceEntry, EvidenceIndex, EvidenceStatus, NotSeenWhy, PathState, Record, ReportState};
use crate::synth::{SynthSession, meta};
use chrono::TimeDelta;

fn secs(s: i64) -> TimeDelta {
    TimeDelta::seconds(s)
}

fn index_of(dir: &Path) -> EvidenceIndex {
    index::read(dir).unwrap()
}

fn bundle(dir: &Path, key: &str) -> EvidenceBundle {
    serde_json::from_str(&gunzip(&dir.join(EVIDENCE_DIR).join(format!("{key}.json.gz")))).unwrap()
}

/// A session with one sample of `wlo1` every `step` s from `from` to `to` (bad from `t0` for `bad` s).
fn session(data_dir: &Path, from: DateTime<Utc>, to: DateTime<Utc>, step: i64, bad: i64) -> PathBuf {
    session_on(data_dir, "wlo1", from, to, step, bad)
}

/// [`session`] with the path `iface`.
fn session_on(data_dir: &Path, iface: &str, from: DateTime<Utc>, to: DateTime<Utc>, step: i64, bad: i64) -> PathBuf {
    let mut s = SynthSession::create(data_dir, &meta("live", from), from).unwrap();
    let mut at = from;
    while at <= to {
        let state = if at >= t0() && at < t0() + secs(bad) { PathState::LanDown } else { PathState::Ok };
        s.write(at, vec![Record::Sample(sample(iface, state, at))]);
        at += secs(step);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    dir
}

#[test]
fn two_keys_in_one_second_get_a_suffix_and_both_are_written() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    process(&dir, &outage(t0(), 10), t0() + secs(70), false).unwrap();
    process(&dir, &outage(t0() + TimeDelta::milliseconds(300), 10), t0() + secs(71), false).unwrap();
    let keys: Vec<_> = index_of(&dir).entries.iter().map(|e| (e.key.clone(), e.status)).collect();
    let k = "outage-20260301T120000Z";
    assert_eq!(keys, vec![(k.to_string(), EvidenceStatus::Written), (format!("{k}-2"), EvidenceStatus::Written)]);
    assert_eq!(bundle(&dir, &format!("{k}-2")).key, format!("{k}-2"));
}

/// ADR 0013 D7 and ADR 0018 D2 rule 6: 5 MB per onset day; then only network-caused (or not
/// known) incidents are written. An outage across 00:00 UTC counts on the day of its onset.
#[test]
fn the_day_limit_counts_by_the_onset_day_and_keeps_network_caused_bundles() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    let day_before = t0() - TimeDelta::hours(12) - secs(10); // 23:59:50 the day before
    index::update(&dir, |i| {
        let mut t = outage(t0(), 10);
        t.onset = t0() - TimeDelta::hours(1);
        let key = index::add_pending(i, &dir, &t);
        index::finish(i, &key, &index::Outcome::Written { bytes: limits::DAY_LIMIT_BYTES, over_target: false }, t0());
    })
    .unwrap();
    let not_network = |onset| Trigger { network_caused: Some(false), ..outage(onset, 10) };
    let idx = index_of(&dir);
    assert!(index::over_day_limit(&idx, &not_network(t0()), 1), "the day of t0 is full");
    assert!(!index::over_day_limit(&idx, &not_network(day_before), 1), "an onset at 23:59:50 counts on the day before");
    assert!(!index::over_day_limit(&idx, &outage(t0(), 10), 1), "not known counts as network-caused");
    assert!(!index::over_day_limit(&idx, &Trigger { network_caused: Some(true), ..outage(t0(), 10) }, 1));
    process(&dir, &not_network(t0()), t0() + secs(70), false).unwrap();
    let last = index_of(&dir).entries.pop().unwrap();
    assert_eq!((last.status, last.reason), (EvidenceStatus::NotWritten, Some(crate::model::NotWrittenReason::DailyLimit)));
    assert!(!dir.join(EVIDENCE_DIR).join(format!("{}.json.gz", last.key)).exists());
}

#[test]
fn in_disk_mode_the_entry_is_not_written() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    process(&dir, &outage(t0(), 10), t0() + secs(70), true).unwrap();
    let [e] = &index_of(&dir).entries[..] else { panic!() };
    assert_eq!((e.status, e.reason), (EvidenceStatus::NotWritten, Some(crate::model::NotWrittenReason::DiskMode)));
}

/// ADR 0018 D4 rule 3 and D3 rule 2: an outage open for 13 min has its head file at onset + 12
/// min; the bundle at the end joins it and deletes it; the middle is a cut of 1 min steps.
#[test]
fn a_13_min_outage_has_a_head_file_that_the_bundle_joins() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = session(tmp.path(), t0() - secs(130), t0() + secs(13 * 60 + 70), 1, 13 * 60);
    let key = head::write_head(&dir, t0()).unwrap();
    assert!(head::read(&dir, &key).is_some(), "the head part is on disk at onset + 12 min");
    process(&dir, &outage(t0(), 13 * 60), t0() + secs(13 * 60 + 60), false).unwrap();
    assert!(head::read(&dir, &key).is_none(), "joined and deleted");
    let b = bundle(&dir, &key);
    let [cut] = &b.window.cut[..] else { panic!("one middle span: {:?}", b.window.cut) };
    assert_eq!((cut.from, cut.to, cut.step_s), (t0() + secs(600), t0() + secs(13 * 60 + 60 - 120), 60));
    assert!(!b.aggregates.is_empty() && b.aggregates.iter().all(|a| a.top_not_ok == Some(PathState::LanDown)));
    let in_middle =
        |v: &serde_json::Value| v["ts"].as_str().is_some_and(|t| t > "2026-03-01T12:10:00.000Z" && t < "2026-03-01T12:12:00.000Z");
    assert!(!b.samples.iter().any(in_middle), "the middle samples are aggregates only");
}

/// A name made from a MAC (task 0486, ADR 0018 D5 MAC row).
const MAC_NAME: &str = "wlx00c0ca123456";

/// ADR 0018 D5 MAC row: every `iface` of a written bundle shows the alias, the aggregates of the
/// cut middle too; the index entry keeps the stored name (rule 2).
#[test]
fn a_mac_form_path_has_its_alias_in_every_part_of_the_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = session_on(tmp.path(), MAC_NAME, t0() - secs(130), t0() + secs(13 * 60 + 70), 1, 13 * 60);
    let t = Trigger { paths: vec![MAC_NAME.into()], ..outage(t0(), 13 * 60) };
    process(&dir, &t, t0() + secs(13 * 60 + 60), false).unwrap();
    let [e] = &index_of(&dir).entries[..] else { panic!() };
    assert_eq!(e.paths, vec![MAC_NAME.to_string()], "the index keeps the stored name");
    let b = bundle(&dir, &e.key);
    assert!(!b.aggregates.is_empty(), "a cut middle");
    let aggregates: Vec<&str> = b.aggregates.iter().map(|a| a.iface.as_str()).collect();
    assert!(aggregates.iter().all(|i| *i == "wifi-usb"), "{aggregates:?}");
    assert!(b.samples.iter().all(|v| v["iface"] == "wifi-usb"));
    let text = gunzip(&dir.join(EVIDENCE_DIR).join(format!("{}.json.gz", e.key)));
    assert!(!text.contains(MAC_NAME), "no MAC in the bundle file");
}

/// ADR 0018 D4 rule 4 and D5 rule 2: a crash entry of a MAC-form path keeps the stored name in its
/// `paths` (the head samples show the alias), so a reader matches it with the stored paths.
#[test]
fn a_crash_entry_of_a_mac_form_path_keeps_the_stored_name() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = session_on(tmp.path(), MAC_NAME, t0() - secs(130), t0() + secs(80), 1, 80);
    head::write_head(&dir, t0()).unwrap();
    let started = t0() + TimeDelta::hours(1);
    head::recover(&dir, &left::pending_keys(&dir), started, started, false).unwrap();
    let [e] = &index_of(&dir).entries[..] else { panic!() };
    assert_eq!(e.paths, vec![MAC_NAME.to_string()]);
}

/// ADR 0018 D4 rule 3: day files that retention removed before the end are `not_kept`.
#[test]
fn middle_days_that_retention_removed_are_not_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let end = t0() + TimeDelta::days(3);
    let dir = session(tmp.path(), t0() - secs(130), end + secs(70), 600, 3 * 86_400);
    for f in crate::list_stream_files(&dir).unwrap() {
        if f.day > t0().date_naive() && f.day < end.date_naive() {
            std::fs::remove_file(&f.path).unwrap();
        }
    }
    std::fs::write(tmp.path().join(".retention-state.json"), b"{}").unwrap();
    process(&dir, &outage(t0(), 3 * 86_400), end + secs(60), false).unwrap();
    let b = bundle(&dir, "outage-20260301T120000Z");
    let kept: Vec<_> = b.not_seen.iter().filter(|n| n.why == NotSeenWhy::NotKept).map(|n| n.from.date_naive()).collect();
    assert_eq!(kept, vec![(t0() + TimeDelta::days(1)).date_naive(), (t0() + TimeDelta::days(2)).date_naive()]);
}

/// ADR 0018 D4 rule 4: a run that stopped with a head file open: the next open ends it at the last
/// stored line, with a `gap` to the restart.
#[test]
fn a_crash_with_an_open_head_file_ends_it_at_the_last_stored_line() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    let key = head::write_head(&dir, t0()).unwrap();
    let started = t0() + TimeDelta::hours(1);
    head::recover(&dir, &left::pending_keys(&dir), started, started, false).unwrap();
    let [e] = &index_of(&dir).entries[..] else { panic!() };
    assert_eq!((e.key.as_str(), e.status, e.paths.clone()), (key.as_str(), EvidenceStatus::Written, vec!["wlo1".to_string()]));
    let b = bundle(&dir, &key);
    assert_eq!(b.window.end, t0() + secs(80), "the last stored line");
    assert!(b.not_seen.iter().any(|n| n.source == "all" && n.why == NotSeenWhy::Gap && n.from == t0() + secs(80) && n.to == started));
    assert!(head::read(&dir, &key).is_none());
}

/// ADR 0018 hard case "crash during a write": the entry stays `pending`, runs again at the next
/// open, and becomes `failed` after `PENDING_MAX`.
#[test]
fn a_pending_entry_runs_again_at_open_and_fails_after_an_hour() {
    for (later, want) in [(TimeDelta::minutes(10), EvidenceStatus::Written), (TimeDelta::hours(2), EvidenceStatus::NotWritten)] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = planted_session(tmp.path(), "live");
        index::update(&dir, |i| index::add_pending(i, &dir, &outage(t0(), 10))).unwrap();
        let now = t0() + secs(70) + later;
        head::recover(&dir, &left::pending_keys(&dir), now, now, false).unwrap();
        let [e]: &[EvidenceEntry] = &index_of(&dir).entries[..] else { panic!() };
        assert_eq!(e.status, want, "{later}");
        assert_eq!(e.report_state, ReportState::NotMade);
    }
}

/// Task 0607: the service stopped, or crashed, with two marks of the same moment in the index. The
/// next open writes both.
#[test]
fn two_pending_marks_of_one_moment_are_two_bundles_at_the_next_open() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = planted_session(tmp.path(), "live");
    let mark = Trigger { kind: EvidenceKind::Mark, ..outage(t0(), 0) };
    index::update(&dir, |i| [0, 1].map(|_| index::add_pending(i, &dir, &mark))).unwrap();
    let now = t0() + secs(70);
    head::recover(&dir, &left::pending_keys(&dir), now, now, false).unwrap();
    let idx = index_of(&dir);
    assert_eq!(idx.entries.iter().map(|e| e.status).collect::<Vec<_>>(), [EvidenceStatus::Written; 2]);
    for e in &idx.entries {
        assert!(index::dir_of(&dir).join(format!("{}.json.gz", e.key)).is_file(), "{}", e.key);
    }
}

/// Stored `ts` decide (clock step); with no `evidence_level` event the level is `not_seen`.
#[test]
fn stored_times_decide_after_a_clock_step_and_no_level_event_is_not_seen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = SynthSession::create(tmp.path(), &meta("live", t0() - secs(200)), t0() - secs(200)).unwrap();
    for i in -130..=5 {
        s.write(t0() + secs(i), vec![Record::Sample(sample("wlo1", PathState::Ok, t0() + secs(i)))]);
    }
    s.write(t0() + secs(6), vec![Record::Event(EventKind::ClockJump { wall_delta_s: -3600.0, mono_delta_s: 1.0 })]);
    s.write(t0() - secs(3600), vec![Record::Sample(sample("eth9", PathState::Ok, t0() - secs(3600)))]);
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    process(&dir, &outage(t0(), 5), t0() + secs(70), false).unwrap();
    let b = bundle(&dir, "outage-20260301T120000Z");
    assert!(b.events.iter().any(|e| e["type"] == "clock_jump"));
    assert!(!b.samples.iter().any(|v| v["iface"] == "eth9"), "a line stamped before the window is not in it");
    assert!(b.not_seen.iter().any(|n| n.source == "levels" && n.why == NotSeenWhy::NotConfigured));
}

struct Fixed(DateTime<Utc>);

impl crate::Clock for Fixed {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

/// The run's path: `StoreHandle::evidence` queues the trigger; the writer's maintenance writes it.
/// The run open made `evidence/` and `evidence/read/` (on Unix with mode 0750).
#[tokio::test(flavor = "multi_thread")]
async fn a_trigger_from_the_handle_is_written_by_the_store() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().to_path_buf();
    // The synthetic writer owns a runtime: it is made and dropped off this one.
    let dir = tokio::task::spawn_blocking(move || planted_session(&data, "live")).await.unwrap();
    let (checks, mut checked) = tokio::sync::mpsc::unbounded_channel();
    let hooks = crate::Hooks {
        clock: Arc::new(Fixed(t0() + secs(90))),
        free_space: Arc::new(move |_| {
            let _ = checks.send(());
            Some(u64::MAX)
        }),
        disk_check_every: std::time::Duration::ZERO,
        ..crate::Hooks::default()
    };
    let (store, _) = crate::open_with(tmp.path(), meta("live", t0()), &crate::model::Storage::default(), (), hooks).await.unwrap();
    for d in [dir.join(EVIDENCE_DIR), dir.join(EVIDENCE_DIR).join(READ_DIR)] {
        let made = std::fs::metadata(&d).unwrap();
        assert!(made.is_dir(), "{}", d.display());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(made.permissions().mode() & 0o777, 0o750, "{}", d.display());
        }
    }
    store.evidence(outage(t0(), 10));
    let mut written = false;
    for _ in 0..60 {
        tokio::time::timeout(std::time::Duration::from_secs(30), checked.recv()).await.unwrap().unwrap();
        written = index::read(&dir).unwrap().entries.iter().any(|e| e.status == EvidenceStatus::Written);
        if written {
            break;
        }
    }
    store.close(serde_json::json!({})).await.unwrap();
    assert!(written, "the store wrote the bundle of the trigger");
}

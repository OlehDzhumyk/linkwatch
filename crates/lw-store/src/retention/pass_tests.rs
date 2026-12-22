//! Retention passes on a temp data dir: real files, a fake clock, time daemon and boot clock.

use super::*;
use crate::model::{RetentionClock, Storage};
use crate::{META_FILE, stream_file_name};
use chrono::{Days, TimeZone};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const STREAMS: [crate::model::Stream; 4] =
    [crate::model::Stream::Samples, crate::model::Stream::Events, crate::model::Stream::Wifi, crate::model::Stream::Host];

struct Fixed(Mutex<DateTime<Utc>>);

impl Clock for Fixed {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// The fake host: wall clock, time daemon, CLOCK_BOOTTIME and boot id.
struct Host {
    clock: Arc<Fixed>,
    synced: Arc<AtomicBool>,
    boot_s: Arc<AtomicU64>,
    boot_id: Arc<Mutex<String>>,
}

impl Host {
    fn new(now: DateTime<Utc>, synced: bool) -> Self {
        Host {
            clock: Arc::new(Fixed(Mutex::new(now))),
            synced: Arc::new(AtomicBool::new(synced)),
            boot_s: Arc::new(AtomicU64::new(1000)),
            boot_id: Arc::new(Mutex::new("boot-a".into())),
        }
    }

    fn hooks(&self) -> Hooks {
        let (synced, boot_s, boot_id) = (self.synced.clone(), self.boot_s.clone(), self.boot_id.clone());
        Hooks {
            synced: Arc::new(move || synced.load(Ordering::Relaxed)),
            boot_s: Arc::new(move || boot_s.load(Ordering::Relaxed)),
            boot_id: Arc::new(move || boot_id.lock().unwrap().clone()),
            incident: Incident::default(),
            every: RETENTION_EVERY,
        }
    }

    /// Moves the wall clock and CLOCK_BOOTTIME on together.
    fn later(&self, secs: u64) {
        let mut t = self.clock.0.lock().unwrap();
        *t += chrono::Duration::seconds(secs as i64);
        self.boot_s.fetch_add(secs, Ordering::Relaxed);
    }

    fn engine(&self, dir: &Path, cfg: Retention, live_last: Option<NaiveDate>, free: Option<u64>) -> Engine {
        Engine {
            data_dir: dir.to_path_buf(),
            live: "live".into(),
            retention: cfg,
            min_free_bytes: Storage::default().min_free_bytes,
            hooks: self.hooks(),
            clock: self.clock.clone(),
            free_space: Arc::new(move |_| free),
            live_last,
            open: None,
            saved: None,
            closed: false,
        }
    }
}

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap()
}

/// The day `n` days before the date of `now()`.
fn ago(n: u64) -> NaiveDate {
    now().date_naive() - Days::new(n)
}

/// Writes one file of `bytes` per stream for `day` of `session` (gzipped name when `gz`).
fn put(dir: &Path, session: &str, day: NaiveDate, gz: bool, bytes: usize) {
    let s = dir.join(session);
    std::fs::create_dir_all(&s).unwrap();
    for st in STREAMS {
        let name = stream_file_name(st, day) + if gz { ".gz" } else { "" };
        std::fs::write(s.join(name), vec![b'x'; bytes]).unwrap();
    }
}

fn has_day(dir: &Path, session: &str, day: NaiveDate) -> usize {
    crate::list_stream_files(&dir.join(session)).unwrap().iter().filter(|f| f.day == day).count()
}

fn age_cfg(days: u32) -> Retention {
    Retention { max_age_days: days, ..Retention::default() }
}

#[test]
fn unsynced_clock_deletes_nothing_by_age_and_the_budget_still_works() {
    let d = tempfile::tempdir().unwrap();
    for n in [60, 50, 40] {
        put(d.path(), "old", ago(n), true, 100);
    }
    put(d.path(), "live", ago(0), false, 100);
    let host = Host::new(now(), false);
    let cfg = Retention { max_age_days: 30, max_bytes: 4 * 100 * 2 + 4 * 10, ..Retention::default() };
    let ev = host.engine(d.path(), cfg, Some(ago(0)), None).pass().unwrap();
    assert_eq!((ev.clock, ev.since), (RetentionClock::Unsynced, Some(now())), "the event says: not in sync since T");
    let rules: Vec<_> = ev.deleted.iter().map(|x| (x.day, x.rule)).collect();
    assert_eq!(rules, vec![(ago(60), RetentionRule::Budget)]);
    assert_eq!(ev.age_backlog_days, 2);
    assert_eq!(has_day(d.path(), "old", ago(50)), 4);
    let status = status(d.path()).unwrap();
    assert_eq!((status.clock, status.age_backlog_days), (RetentionClock::Unsynced, 2), "linkwatch check reads it");
}

#[test]
fn a_day_goes_with_all_its_streams_and_the_session_dir_stays() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "old", ago(40), true, 10);
    put(d.path(), "old", ago(40), false, 10); // a day whose compression waits: both forms
    put(d.path(), "old", ago(20), true, 10);
    std::fs::write(d.path().join("old").join(META_FILE), b"{}").unwrap();
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), Some(u64::MAX)).pass().unwrap();
    assert_eq!(ev.deleted.len(), 1);
    assert_eq!(ev.deleted[0].bytes, 8 * 10, "every file of the day");
    assert_eq!(has_day(d.path(), "old", ago(40)), 0);
    assert_eq!(has_day(d.path(), "old", ago(20)), 4);
    assert!(d.path().join("old").join(META_FILE).exists());
}

#[test]
fn the_plain_current_day_counts_at_its_size_after_the_gzip() {
    // 23:00: today is plain and large; after the gzip at midnight it fits the budget, so the old
    // day must stay.
    let d = tempfile::tempdir().unwrap();
    let plain = GZ_RATIO * 100;
    put(d.path(), "old", ago(5), true, 100);
    put(d.path(), "live", ago(0), false, plain as usize);
    let cfg = Retention { max_bytes: 4 * 100 + 4 * 100 + 10, ..Retention::default() };
    let host = Host::new(now(), true);
    let ev = host.engine(d.path(), cfg, Some(ago(0)), None).pass();
    assert!(ev.is_some_and(|e| e.deleted.is_empty() && e.over_budget_bytes.is_none()));
    assert_eq!(has_day(d.path(), "old", ago(5)), 4);
}

const GZ_RATIO: u64 = crate::limits::GZ_RATIO_EST;

#[test]
fn a_crash_after_the_unlink_keeps_the_count_and_one_before_it_loses_nothing() {
    let d = tempfile::tempdir().unwrap();
    for n in 40..46 {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), None).pass().unwrap();
    assert_eq!(ev.deleted.len(), 2, "a new boot is suspect: 2 age days");
    let saved = state_file::read(d.path()).unwrap();
    assert_eq!(saved.capped_at.len(), 2);
    // The process dies after the unlink; a restart on the same boot, 1 h later.
    host.later(3600);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), None).pass();
    assert!(ev.is_none_or(|e| e.deleted.is_empty()), "no extra age day after a crash");
    // A crash between the reservation and the unlink: the count is raised, the days are there.
    let mut s = state_file::read(d.path()).unwrap();
    s.reserved = vec![("old".into(), ago(43))];
    state_file::write(d.path(), &s).unwrap();
    host.later(3600);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), None).pass();
    assert!(ev.is_none_or(|e| e.deleted.is_empty()));
    assert_eq!(has_day(d.path(), "old", ago(43)), 4, "nothing lost");
    assert!(state_file::read(d.path()).unwrap().reserved.is_empty(), "the next pass clears the list");
}

/// Review 0448 f4: the reservation comes before the unlink. When the state file cannot be
/// written, no day goes by age; the budget still deletes.
#[test]
fn no_age_day_goes_when_the_reservation_cannot_be_written() {
    let d = tempfile::tempdir().unwrap();
    for n in 40..45 {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    std::fs::create_dir(state_file::path(d.path())).unwrap(); // the state file cannot be written
    let host = Host::new(now(), true);
    let cfg = Retention { max_age_days: 30, max_bytes: 90, ..Retention::default() };
    let ev = host.engine(d.path(), cfg, Some(ago(0)), None).pass().unwrap();
    let rules: Vec<_> = ev.deleted.iter().map(|x| x.rule).collect();
    assert!(!rules.contains(&RetentionRule::Age), "no age day without its reservation: {rules:?}");
    assert!(rules.contains(&RetentionRule::Budget), "the budget still deletes: {rules:?}");
}

/// A crash between the reservation and the unlink: 1 capped day noted, its day still listed.
/// The next pass deletes at most 1 more age day in the window.
#[test]
fn a_crash_before_the_unlink_allows_only_the_rest_of_the_cap() {
    let d = tempfile::tempdir().unwrap();
    for n in 40..46 {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    host.engine(d.path(), Retention { max_bytes: 1 << 40, ..Retention::default() }, Some(ago(0)), None).pass();
    let mut s = state_file::read(d.path()).unwrap();
    assert_eq!(s.clock, RetentionClock::Suspect);
    clock_state::note_capped(&mut s, 1);
    s.reserved = vec![("old".into(), ago(45))];
    state_file::write(d.path(), &s).unwrap();
    host.later(3600);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), None).pass();
    let ages = ev.map_or(0, |e| e.deleted.iter().filter(|x| x.rule == RetentionRule::Age).count());
    assert_eq!(ages, 1, "2 per 24 h, 1 already noted");
}

#[test]
fn a_reboot_loop_deletes_at_most_2_age_days_in_all() {
    let d = tempfile::tempdir().unwrap();
    for n in 40..60 {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    for boot in 0..6 {
        *host.boot_id.lock().unwrap() = format!("boot-{boot}");
        host.boot_s.store(30, Ordering::Relaxed);
        let mut e = host.engine(d.path(), age_cfg(30), Some(ago(0)), None);
        for _ in 0..20 {
            e.pass();
            host.later(3600);
        }
        e.close(); // or a power cut: the same for the count
    }
    let left = (40..60).filter(|&n| has_day(d.path(), "old", ago(n)) > 0).count();
    assert_eq!(left, 18);
}

#[test]
fn a_clock_wrong_forward_at_open_makes_nothing_more_old() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "old", ago(60), true, 10);
    put(d.path(), "old", ago(45), true, 10);
    put(d.path(), "live", ago(1), true, 10);
    // The clock is 300 days ahead; the Start record of the run writes a day file of that day
    // after `open`. The reference day comes from the list before it: the newest day + 1 = today.
    let host = Host::new(now() + chrono::Duration::days(300), true);
    let mut e = host.engine(d.path(), age_cfg(30), Some(ago(1)), None);
    put(d.path(), "live", ago(0) + Days::new(300), false, 10);
    let ev = e.pass().unwrap();
    assert_eq!(ev.deleted.iter().map(|x| x.day).collect::<Vec<_>>(), vec![ago(60), ago(45)]);
    assert_eq!(ev.age_backlog_days, 0);
    assert_eq!(ev.ahead_days, Some(301), "the event says: the clock moved N days ahead of the newest data");
    assert_eq!(has_day(d.path(), "live", ago(1)), 4);
}

/// Task 0326 round 2b (ADR 0013 D3 guard 4): with the queue of the run, the pass of `stable` leaves
/// the age days to one job on the queue; that job deletes them. Without the queue the pass does.
#[test]
fn in_stable_the_age_days_go_in_the_job_of_the_queue_not_in_the_pass() {
    let d = tempfile::tempdir().unwrap();
    for n in [70, 65, 60, 55, 50, 45, 40] {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    let mut e = host.engine(d.path(), age_cfg(30), Some(ago(0)), Some(u64::MAX));
    let (first, _) = e.pass_with(true);
    assert_eq!(first.map(|ev| ev.deleted.len()), Some(2), "suspect: the capped days go in the pass, as before");
    host.later(25 * 3600);
    let (ev, wanted) = e.pass_with(true);
    assert_eq!(ev.as_ref().map(|ev| ev.clock), Some(RetentionClock::Stable));
    assert!(ev.is_some_and(|ev| ev.deleted.is_empty()), "the pass deletes no age day");
    assert!(wanted, "old days wait: a job is wanted");
    assert_eq!(has_day(d.path(), "old", ago(60)), 4);
    let (job, wanted) = e.pass_with(false);
    assert_eq!(job.map(|ev| ev.deleted.len()), Some(5), "the job deletes the old days");
    assert!(!wanted);
    let (_, wanted) = e.pass_with(true);
    assert!(!wanted, "no old day left: no job");
}

/// Review r1 f7 of round 2b: while the age job waits on a busy queue, the next hourly pass still
/// leaves the age days to it and puts no second job on the queue.
#[test]
fn while_the_age_job_waits_the_next_pass_leaves_its_days_and_queues_no_second_job() {
    let d = tempfile::tempdir().unwrap();
    for n in [70, 65, 60, 55, 50, 45, 40] {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), true);
    let engine = Arc::new(Mutex::new(host.engine(d.path(), age_cfg(30), Some(ago(0)), Some(u64::MAX))));
    // A busy queue: it keeps the jobs and runs none.
    type Job = Box<dyn FnOnce() + Send>;
    let held: Arc<Mutex<Vec<Job>>> = Arc::default();
    let queue: HeavySubmit = {
        let held = held.clone();
        Arc::new(move |job| {
            held.lock().unwrap().push(job);
            true
        })
    };
    let (tx, _rx) = mpsc::channel();
    let pending = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let job = || AgeJob { queue: Some(queue.clone()), tx: tx.clone(), pending: pending.clone() };
    hourly_pass(&engine, job()); // suspect: the capped days
    host.later(25 * 3600);
    hourly_pass(&engine, job());
    assert_eq!(held.lock().unwrap().len(), 1, "stable: one age job waits");
    // (pass, age days left after it)
    for (pass, left) in [("one hour later", 4), ("two hours later", 4)] {
        host.later(3600);
        let ev = hourly_pass(&engine, job());
        assert!(ev.is_none_or(|ev| ev.deleted.is_empty()), "{pass}: the pass deletes an age day of the job");
        assert_eq!(has_day(d.path(), "old", ago(60)), left, "{pass}");
        assert_eq!(held.lock().unwrap().len(), 1, "{pass}: no second job");
    }
    let first = held.lock().unwrap().remove(0);
    first();
    assert_eq!(has_day(d.path(), "old", ago(60)), 0, "the job deletes the old days");
}

/// The writer runs the pass from `maintain`, writes its event, and keeps the days of the open
/// incident; `close` waits for the pass. With retention off nothing runs.
#[tokio::test]
async fn the_writer_runs_the_pass_and_writes_its_event() {
    let d = tempfile::tempdir().unwrap();
    for n in [50, 45, 44, 43] {
        put(d.path(), "old", ago(n), true, 10);
    }
    let host = Host::new(now(), true);
    let mut hooks = crate::Hooks { clock: host.clock.clone(), free_space: Arc::new(|_| Some(0)), ..crate::Hooks::default() };
    hooks.retention = host.hooks();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cfg = Storage { retention: Retention { max_age_days: 30, ..Retention::default() }, ..Storage::default() };
    let (store, _) = crate::open_with(d.path(), crate::synth::meta("live", now()), &cfg, Events(tx), hooks).await.unwrap();
    let ev = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(EventKind::Retention(e)) = rx.recv().await {
                break e;
            }
        }
    })
    .await
    .unwrap();
    store.set_open_incident(None);
    store.close(serde_json::json!({})).await.unwrap();
    assert_eq!(ev.deleted.len(), 4, "free space 0: age (2) then free space; got {ev:?}");
    assert!(state_file::read(d.path()).is_some());
}

/// Review 0448 f5: the onset sent through `StoreHandle::set_open_incident` reaches the pass. At
/// no free space the days of the open incident stay; another old day of the session goes.
#[tokio::test]
async fn the_open_incident_from_the_handle_keeps_its_days_at_low_free_space() {
    let d = tempfile::tempdir().unwrap();
    for n in [12, 10, 9, 8, 6] {
        put(d.path(), "live", ago(n), true, 10);
    }
    let host = Host::new(now(), true);
    let free = Arc::new(AtomicU64::new(u64::MAX));
    let f = free.clone();
    let mut hooks = crate::Hooks {
        clock: host.clock.clone(),
        free_space: Arc::new(move |_| Some(f.load(Ordering::Relaxed))),
        disk_check_every: Duration::ZERO,
        ..crate::Hooks::default()
    };
    hooks.retention = Hooks { every: Duration::ZERO, ..host.hooks() };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cfg = Storage { retention: Retention { max_bytes: 1 << 40, ..Retention::default() }, ..Storage::default() };
    let (store, _) = crate::open_with(d.path(), crate::synth::meta("live", now()), &cfg, Events(tx), hooks).await.unwrap();
    let onset = ago(10).and_hms_opt(0, 1, 0).unwrap().and_utc(); // keeps ago(11) to ago(9)
    store.set_open_incident(Some(onset));
    free.store(0, Ordering::Relaxed);
    let ev = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(EventKind::Retention(e)) = rx.recv().await
                && !e.deleted.is_empty()
            {
                break e;
            }
        }
    })
    .await
    .unwrap();
    store.close(serde_json::json!({})).await.unwrap();
    let gone: Vec<_> = ev.deleted.iter().map(|x| x.day).collect();
    assert_eq!(gone, vec![ago(12), ago(8)], "the incident days ago(10) and ago(9) stay; ago(6) is the newest of the session");
    assert_eq!((has_day(d.path(), "live", ago(10)), has_day(d.path(), "live", ago(9))), (4, 4));
}

/// Task 0583: a boot before the first NTP sync. The callback of `open` says "not in sync" at the
/// first pass and "in sync" later: a value read once at open would stop age deletion for the run.
#[tokio::test]
async fn age_deletion_starts_when_the_sync_comes_after_the_open() {
    let d = tempfile::tempdir().unwrap();
    for n in [50, 45, 40] {
        put(d.path(), "old", ago(n), true, 10);
    }
    put(d.path(), "live", ago(0), false, 10);
    let host = Host::new(now(), false);
    let ntp = host.synced.clone();
    let check: SyncCheck = Arc::new(move || ntp.load(Ordering::Relaxed));
    let mut hooks = crate::Hooks { clock: host.clock.clone(), free_space: Arc::new(|_| Some(u64::MAX)), ..crate::Hooks::new(check) };
    hooks.retention.every = Duration::ZERO;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cfg = Storage { retention: age_cfg(30), ..Storage::default() };
    let (store, _) = crate::open_with(d.path(), crate::synth::meta("live", now()), &cfg, Events(tx), hooks).await.unwrap();
    // (the time daemon from now on, the state of the next event, age days deleted)
    for (synced, clock, deleted) in [(false, RetentionClock::Unsynced, 0), (true, RetentionClock::Suspect, 2)] {
        host.synced.store(synced, Ordering::Relaxed);
        let next = async {
            loop {
                if let Some(EventKind::Retention(e)) = rx.recv().await {
                    break e;
                }
            }
        };
        let ev = tokio::time::timeout(Duration::from_secs(30), next).await.unwrap();
        assert_eq!((ev.clock, ev.deleted.len()), (clock, deleted), "synced {synced}: {ev:?}");
    }
    store.close(serde_json::json!({})).await.unwrap();
}

#[tokio::test]
async fn with_retention_off_the_writer_deletes_nothing_also_with_no_free_space() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "old", ago(400), true, 10);
    let host = Host::new(now(), true);
    // Each disk check of `maintain` says "no free space" and counts itself; a pass would read the
    // time daemon first.
    let (checks, mut checked) = tokio::sync::mpsc::unbounded_channel();
    let free_space: crate::FreeSpaceFn = Arc::new(move |_| {
        let _ = checks.send(());
        Some(0)
    });
    let asked = Arc::new(AtomicBool::new(false));
    let mut hooks = crate::Hooks { clock: host.clock.clone(), free_space, disk_check_every: Duration::ZERO, ..crate::Hooks::default() };
    hooks.retention = host.hooks();
    let a = asked.clone();
    hooks.retention.synced = Arc::new(move || {
        a.store(true, Ordering::Relaxed);
        true
    });
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let (store, _) = crate::open_with(d.path(), crate::synth::meta("live", now()), &Storage::default(), Events(tx), hooks).await.unwrap();
    store.send(crate::model::Record::Event(EventKind::Note { text: "x".into() }));
    // Three runs of `maintain`: a pass that the first one started has ended by the third.
    for _ in 0..3 {
        tokio::time::timeout(Duration::from_secs(30), checked.recv()).await.unwrap().unwrap();
    }
    store.close(serde_json::json!({})).await.unwrap();
    assert!(!asked.load(Ordering::Relaxed), "no retention pass ran");
    assert_eq!(has_day(d.path(), "old", ago(400)), 4);
    assert!(state_file::read(d.path()).is_none(), "no state file: retention never ran");
}

/// The events the writer wrote.
struct Events(tokio::sync::mpsc::UnboundedSender<EventKind>);

impl crate::Sink for Events {
    fn written(&self, env: Arc<crate::model::Envelope>) {
        if let Record::Event(e) = &env.rec {
            let _ = self.0.send(e.clone());
        }
    }
}

/// ADR 0018 D4 rule 2: a pass between the clear of the open-incident onset and the bundle write
/// keeps the days of the trigger: first while it waits in the queue, then by its `pending` entry.
/// An entry pending for over an hour protects nothing.
#[test]
fn a_queued_trigger_and_a_pending_entry_keep_their_days_until_the_bundle_is_written() {
    use crate::evidence::{Trigger, index};
    use crate::model::EvidenceKind;
    let onset = ago(3).and_hms_opt(0, 0, 30).unwrap().and_utc(); // window from ago(4) 23:58:30
    let trigger = |end| Trigger { kind: EvidenceKind::Outage, onset, end, paths: vec!["wlo1".into()], network_caused: None, live: None };
    let gone = |queued: bool, end: DateTime<Utc>| {
        let d = tempfile::tempdir().unwrap();
        for n in [6, 4, 3, 2, 0] {
            put(d.path(), "live", ago(n), true, 10);
        }
        let host = Host::new(now(), true);
        let e = host.engine(d.path(), Retention { max_bytes: 1 << 40, ..Retention::default() }, Some(ago(0)), Some(0));
        if queued {
            e.hooks.incident.evidence.lock().unwrap().push(trigger(end));
        } else {
            let s = d.path().join("live");
            crate::evidence::make_dirs(&s).unwrap();
            index::update(&s, |i| index::add_pending(i, &s, &trigger(end))).unwrap();
        }
        let mut e = e;
        let ev = e.pass().unwrap();
        ev.deleted.iter().map(|x| x.day).collect::<Vec<_>>()
    };
    let recent = now() - chrono::Duration::minutes(30);
    assert_eq!(gone(true, recent), vec![ago(6)], "the queued trigger keeps ago(4) to ago(2) (3 days)");
    assert_eq!(gone(false, recent), vec![ago(6)], "its pending entry keeps them too");
    let old = now() - chrono::Duration::hours(2);
    assert_eq!(gone(false, old), vec![ago(6), ago(4), ago(3), ago(2)], "pending for over 1 h: failed, protects nothing");
}

/// Task 0610: the same for a closed session, whose bundle a job or the recovery writes. An old entry
/// keeps its days only while the session has a job.
#[test]
fn a_pending_entry_of_a_closed_session_keeps_its_days() {
    use crate::evidence::{Trigger, add_pending_for_test, hold_for_test};
    let onset = ago(3).and_hms_opt(0, 0, 30).unwrap().and_utc(); // window from ago(4) 23:58:30
    let gone = |ended: chrono::Duration, job: bool| {
        let d = tempfile::tempdir().unwrap();
        let closed = d.path().join("closed");
        for n in [6, 4, 3, 2] {
            put(d.path(), "closed", ago(n), true, 10);
        }
        put(d.path(), "live", ago(0), false, 10);
        let (kind, end) = (crate::model::EvidenceKind::Outage, now() - ended);
        add_pending_for_test(&closed, &Trigger { kind, onset, end, paths: vec!["wlo1".into()], network_caused: None, live: None });
        let _job = job.then(|| hold_for_test(&closed));
        let host = Host::new(now(), true);
        let mut e = host.engine(d.path(), Retention { max_bytes: 1 << 40, ..Retention::default() }, Some(ago(0)), Some(0));
        e.pass().unwrap().deleted.iter().map(|x| x.day).collect::<Vec<_>>()
    };
    let (recent, old) = (chrono::Duration::minutes(30), chrono::Duration::hours(2));
    let all = vec![ago(6), ago(4), ago(3), ago(2)];
    assert_eq!([gone(recent, false), gone(old, true), gone(old, false)], [vec![ago(6)], vec![ago(6)], all]);
}

/// Task 0326 round 2d: in `stable` the pass deletes bundle files by the index and the `read/<key>`
/// marks (read: 180 days, unread: 365 days), keeps their entries, never rewrites `index.json`, and
/// a session with no `evidence/` dir is no problem. In `suspect` the old bundles wait.
#[test]
fn bundles_go_by_age_and_the_index_stays_as_it_is() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "plain", ago(10), true, 10); // an old session with no evidence dir
    put(d.path(), "live", ago(0), false, 10);
    let s = d.path().join("live");
    crate::evidence::make_dirs(&s).unwrap();
    let later = now() + chrono::Duration::hours(25); // the time of the second pass
    let add = |age: u64, read: bool| add_bundle(&s, later.date_naive() - Days::new(age), read);
    let [r181, r100, u366, u364] = [add(181, true), add(100, true), add(366, false), add(364, false)];
    let index_file = s.join("evidence").join("index.json");
    let before = std::fs::read(&index_file).unwrap();
    let file = |k: &(String, NaiveDate)| s.join("evidence").join(format!("{}.json.gz", k.0)).exists();
    let host = Host::new(now(), true);
    let mut e = host.engine(d.path(), age_cfg(30), Some(ago(0)), Some(u64::MAX));
    let (_, wanted) = e.pass_with(true);
    assert!(!wanted, "suspect: no age job");
    assert!([&r181, &r100, &u366, &u364].into_iter().all(&file), "suspect: no bundle goes by age");
    host.later(25 * 3600);
    let (ev, wanted) = e.pass_with(true);
    assert!(ev.is_none_or(|ev| ev.deleted.is_empty()) && wanted, "stable with a queue: the old bundles wait for the age job");
    let ev = e.pass_with(false).0.unwrap();
    let got: Vec<_> = ev.deleted.iter().map(|x| (x.session.as_str(), x.day, x.rule, x.bytes)).collect();
    assert_eq!(got, vec![("live", r181.1, RetentionRule::BundleAge, 100), ("live", u366.1, RetentionRule::BundleAge, 100)]);
    assert_eq!([file(&r181), file(&r100), file(&u366), file(&u364)], [false, true, false, true]);
    assert_eq!(std::fs::read(&index_file).unwrap(), before, "the pass never writes index.json");
    assert_eq!(has_day(d.path(), "plain", ago(10)), 4);
    assert!(e.pass_with(false).0.is_none_or(|ev| ev.deleted.is_empty()), "a deleted bundle is not counted again");
}

/// One written outage bundle of 100 bytes with its onset at noon of `day`, written on that day (not
/// protected by the write day); with a `read/<key>` mark when `read`. Returns its key and day.
fn add_bundle(s: &Path, day: NaiveDate, read: bool) -> (String, NaiveDate) {
    use crate::evidence::{Trigger, index, mark_read};
    use crate::model::EvidenceKind;
    let onset = day.and_hms_opt(12, 0, 0).unwrap().and_utc();
    let t = Trigger { kind: EvidenceKind::Outage, onset, end: onset, paths: vec![], network_caused: Some(true), live: None };
    let written = index::Outcome::Written { bytes: 100, over_target: false };
    let key = index::update(s, |i| {
        let k = index::add_pending(i, s, &t);
        index::finish(i, &k, &written, onset);
        k
    })
    .unwrap();
    std::fs::write(s.join("evidence").join(format!("{key}.json.gz")), vec![b'x'; 100]).unwrap();
    if read {
        mark_read(s, &key).unwrap();
    }
    (key, day)
}

/// Review b11 r2 f1: `free_space` deletes day files and read bundles under the same rule; each row
/// of the event says which it is, so the event list counts bundles apart from days.
#[test]
fn a_free_space_pass_marks_its_bundle_rows_as_bundles() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "old", ago(5), true, 10);
    put(d.path(), "live", ago(0), false, 10);
    let s = d.path().join("live");
    crate::evidence::make_dirs(&s).unwrap();
    let keys: Vec<_> = [5, 6, 7].map(|n| add_bundle(&s, ago(n), true).0).into();
    let host = Host::new(now(), true);
    let ev = host.engine(d.path(), age_cfg(30), Some(ago(0)), Some(0)).pass().unwrap();
    let got: Vec<_> = ev.deleted.iter().map(|x| (x.session.as_str(), x.rule, x.bundle)).collect();
    let want = [("live", RetentionRule::FreeSpace, true); 3].into_iter().chain([("old", RetentionRule::FreeSpace, false)]);
    assert_eq!(got, want.collect::<Vec<_>>(), "3 bundles and 1 day, each marked");
    assert!(keys.iter().all(|k| !s.join("evidence").join(format!("{k}.json.gz")).exists()));
}

/// An event written before the `bundle` field reads its rows as days.
#[test]
fn an_old_retention_row_without_the_bundle_field_is_a_day() {
    let row = r#"{"session":"s","day":"2026-01-01","rule":"free_space","bytes":1}"#;
    assert!(!serde_json::from_str::<RetentionDeletion>(row).unwrap().bundle);
}

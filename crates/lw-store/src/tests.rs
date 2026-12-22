//! Store tests: seq continuity, crash recovery, rotation, compression, locking, drops.

use super::synth::SynthSession;
use super::*;
use crate::hooks::CompressFn;
use crate::model::{EventKind, IfaceRole, LinkState, MultiResult, PathState, Sample};
use chrono::TimeZone;
use std::sync::Mutex;
use tokio::sync::broadcast;

mod disk_window;
mod fs_d07_clock_step;
mod late_writer;
mod later_bundle;
mod meta_adapters; // task 0662
mod receipt;
mod sync_writer;

struct TestClock(Mutex<DateTime<Utc>>);

impl TestClock {
    fn at(t: DateTime<Utc>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(t)))
    }
    fn set(&self, t: DateTime<Utc>) {
        *self.0.lock().unwrap() = t;
    }
}

impl Clock for TestClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

fn hooks(clock: Arc<TestClock>) -> Hooks {
    Hooks { clock, free_space: Arc::new(|_| Some(u64::MAX)), disk_check_every: Duration::ZERO, ..Hooks::default() }
}

fn t(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, mi, s).unwrap()
}

fn meta(session: &str) -> SessionMeta {
    SessionMeta {
        v: 1,
        session: session.into(),
        started: Utc::now(),
        host: "test".into(),
        version: "0.0.0".into(),
        point: Some("B1/F1/R1".into()),
        label: None,
        note: None,
        config: serde_json::json!({}),
        host_id: None,
        tz_offset_s: None,
        clock_synced: None,
        network: None,
        targets: Vec::new(),
        signals: None,
        adapters: Vec::new(),
    }
}

fn cfg() -> Storage {
    Storage { queue: 64, fsync_s: 0, ..Storage::default() }
}

/// What the writer told its sink.
#[derive(Default)]
struct Seen {
    events: Vec<Arc<Envelope>>,
    dropped_records: u64,
}

/// A sink that keeps what the writer published: every envelope goes to `feed`, events are kept.
#[derive(Clone)]
struct Live {
    feed: broadcast::Sender<Arc<Envelope>>,
    seen: Arc<Mutex<Seen>>,
}

impl Live {
    fn new() -> Self {
        Self { feed: broadcast::channel(1024).0, seen: Arc::default() }
    }

    fn snapshot(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }
}

impl Sink for Live {
    fn written(&self, env: Arc<Envelope>) {
        if matches!(env.rec, Record::Event(_)) {
            self.seen.lock().unwrap().events.push(env.clone());
        }
        let _ = self.feed.send(env);
    }

    fn dropped_total(&self, total: u64) {
        self.seen.lock().unwrap().dropped_records = total;
    }
}

fn note(s: &str) -> Record {
    Record::Event(EventKind::Note { text: s.into() })
}

fn sample() -> Record {
    Record::Sample(Sample {
        v6: Default::default(),
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        link: Some(LinkState::default()),
        gw: None,
        isp: None,
        net: MultiResult { ok: 1, of: 1, rtt_ms: Some(10.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Ok,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    })
}

async fn wait_feed(rx: &mut broadcast::Receiver<Arc<Envelope>>, n: usize) -> Vec<Arc<Envelope>> {
    let mut out = Vec::new();
    while out.len() < n {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.expect("feed timeout").expect("feed closed");
        out.push(e);
    }
    out
}

fn all_seqs(dir: &Path) -> Vec<u64> {
    let mut v: Vec<u64> = Stream::ALL.iter().flat_map(|s| read::iter(dir, *s).map(|e| e.seq)).collect();
    v.sort_unstable();
    v
}

/// Task 0581: the writer cuts the time to milliseconds, so a time at .000 and at .120 read back
/// as the same instant, whatever text the line has (chrono writes no fraction for .000).
#[tokio::test]
async fn a_time_at_zero_and_at_120_ms_reads_back_as_the_same_instant() {
    let t0 = t(2026, 3, 1, 12, 0, 0);
    for ms in [0, 120] {
        let d = tempfile::tempdir().unwrap();
        let at = t0 + chrono::TimeDelta::milliseconds(ms);
        let (h, _) = open_with(d.path(), meta("ms"), &cfg(), Live::new(), hooks(TestClock::at(at))).await.unwrap();
        h.send(note("n"));
        h.close(serde_json::json!({})).await.unwrap();
        let got: Vec<_> = Stream::ALL.iter().flat_map(|s| read::iter(&d.path().join("ms"), *s).map(|e| e.ts)).collect();
        assert_eq!(got, vec![at], "{ms} ms");
    }
}

#[tokio::test]
async fn seq_continues_across_reopen() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let (h, info) = open_with(d.path(), meta("s1"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    assert_eq!(info.next_seq, 0);
    assert!(info.gap_s.is_none());
    for i in 0..5 {
        h.send(note(&format!("n{i}")));
        h.send(sample());
    }
    h.close(serde_json::json!({"ok": true})).await.unwrap();

    let (h, info) = open_with(d.path(), meta("s1"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    assert_eq!(info.next_seq, 10);
    h.send(note("again"));
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("s1");
    assert_eq!(all_seqs(&dir), (0..11).collect::<Vec<_>>());
    assert!(dir.join(META_FILE).exists());
    assert_eq!(read::summary(&dir), Some(serde_json::json!({"dropped_records": 0})));
    let s = read::sessions(d.path());
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].1.session, "s1");
}

#[tokio::test]
async fn fs_d01_truncated_line_is_recovered() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    for i in 0..3 {
        h.send(note(&i.to_string()));
    }
    h.close(serde_json::json!({})).await.unwrap();

    let file = d.path().join("s").join("events-20260301.jsonl");
    let good = fs::read(&file).unwrap();
    let mut torn = good.clone();
    torn.extend_from_slice(b"{\"v\":1,\"run\":\"x\",\"seq\":3,\"ts\":\"2026-03");
    fs::write(&file, &torn).unwrap();

    let (h, info) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    assert_eq!(info.next_seq, 3);
    assert_eq!(fs::read(&file).unwrap(), good);
    h.send(note("after"));
    h.close(serde_json::json!({})).await.unwrap();

    let mut it = read::iter(&d.path().join("s"), Stream::Events);
    let seqs: Vec<u64> = it.by_ref().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![0, 1, 2, 3]);
    assert_eq!(it.skipped(), 0);
}

#[tokio::test]
async fn rotation_and_gzip_across_day_boundary() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 1, 1, 23, 59, 58));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live.clone(), hk).await.unwrap();
    h.send(note("day1"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;

    clock.set(t(2026, 1, 2, 0, 0, 1));
    h.send(note("day2"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;
    // `close` cancels a compression that waits, so wait for both day1 files first.
    finished.recv().await.unwrap();
    finished.recv().await.unwrap();
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("s");
    for s in ["events", "samples"] {
        assert!(dir.join(format!("{s}-20260101.jsonl.gz")).exists(), "{s} day1 gz");
        assert!(!dir.join(format!("{s}-20260101.jsonl")).exists(), "{s} day1 plain removed");
        assert!(dir.join(format!("{s}-20260102.jsonl")).exists(), "{s} day2 plain");
    }
    let texts: Vec<String> = read::iter(&dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["day1", "day2"]);
    let samples: Vec<Envelope> = read::iter(&dir, Stream::Samples).collect();
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0].ts.date_naive(), t(2026, 1, 1, 0, 0, 0).date_naive());
    assert_eq!(live.snapshot().events.len(), 2);
}

#[tokio::test]
async fn fs_d02_reader_merges_gz_and_plain_without_duplicates() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 2, 1, 10, 0, 0));
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    for i in 0..3 {
        h.send(note(&i.to_string()));
    }
    h.close(serde_json::json!({})).await.unwrap();
    let dir = d.path().join("s");
    let plain = dir.join("events-20260201.jsonl");
    let copy = fs::read(&plain).unwrap();
    // Simulate a crash after the .gz rename but before removal of the .jsonl.
    compress::compress_file(&plain).unwrap();
    fs::write(&plain, &copy).unwrap();
    // A malformed line inside the plain file is skipped and counted.
    let mut extra = copy.clone();
    extra.extend_from_slice(b"not json\n");
    fs::write(&plain, &extra).unwrap();

    let mut it = read::iter(&dir, Stream::Events);
    let seqs: Vec<u64> = it.by_ref().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![0, 1, 2]);
    assert_eq!(it.skipped(), 1);

    // Reopen next day: the duplicate is removed by recovery, seq continues.
    clock.set(t(2026, 2, 2, 10, 0, 0));
    let (h, info) = open_with(d.path(), meta("s"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    assert_eq!(info.next_seq, 3);
    assert!(!plain.exists());
    h.send(note("3"));
    h.close(serde_json::json!({})).await.unwrap();
    assert_eq!(all_seqs(&dir), vec![0, 1, 2, 3]);
}

#[tokio::test]
async fn fs_d05_second_instance_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let (h, _) = open_with(d.path(), meta("a"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    let err = match open_with(d.path(), meta("b"), &cfg(), Live::new(), hooks(clock.clone())).await {
        Ok(_) => panic!("second open must fail"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("another linkwatch instance"), "{err}");
    h.close(serde_json::json!({})).await.unwrap();
    let (h, _) = open_with(d.path(), meta("b"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    h.close(serde_json::json!({})).await.unwrap();
}

#[tokio::test]
async fn fs_d04_full_queue_counts_drops_and_reports_once() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let live = Live::new();
    let c = Storage { queue: 2, ..cfg() };
    let (h, _) = open_with(d.path(), meta("s"), &c, live.clone(), hooks(clock)).await.unwrap();
    // The writer task cannot run between these calls (current-thread runtime, no await).
    for i in 0..10 {
        h.send(note(&i.to_string()));
    }
    assert_eq!(h.dropped(), 8);
    h.close(serde_json::json!({})).await.unwrap();

    let evs: Vec<Envelope> = read::iter(&d.path().join("s"), Stream::Events).collect();
    let drops: Vec<u64> = evs
        .iter()
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::DroppedRecords { count }) => Some(count),
            _ => None,
        })
        .collect();
    assert_eq!(drops, vec![8]);
    assert_eq!(evs.len(), 3);
    assert_eq!(live.snapshot().dropped_records, 8);
}

#[tokio::test]
async fn fs_d03_disk_pressure_drops_samples_keeps_events() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let free = Arc::new(AtomicU64::new(u64::MAX));
    let f2 = free.clone();
    let hk = Hooks { free_space: Arc::new(move |_| Some(f2.load(Ordering::Relaxed))), ..hooks(clock) };
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live, hk).await.unwrap();
    h.send(sample());
    wait_feed(&mut feed, 1).await;
    free.store(cfg().min_free_bytes - 1, Ordering::Relaxed);
    h.send(sample());
    h.send(note("kept"));
    // DiskPressure + sample + note
    wait_feed(&mut feed, 3).await;
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("s");
    assert_eq!(read::iter(&dir, Stream::Samples).count(), 1);
    let modes: Vec<String> = read::iter(&dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::DiskPressure { mode, .. }) => Some(mode),
            _ => None,
        })
        .collect();
    assert_eq!(modes, vec!["events_only"]);
    // And the note, and since task 0598 the count of the skipped sample at close.
    assert_eq!(read::iter(&dir, Stream::Events).count(), 3);
}

#[tokio::test]
async fn fs_b07_heartbeat_gives_gap_on_next_open() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let (h, _) = open_with(d.path(), meta("s1"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    h.send(Record::Heartbeat { uptime_s: 1.0 });
    h.close(serde_json::json!({})).await.unwrap();
    assert!(d.path().join("s1").join(HEARTBEAT_FILE).exists());

    clock.set(t(2026, 3, 1, 12, 1, 40));
    // A new session must not report another session's downtime as its own gap.
    let (h, info) = open_with(d.path(), meta("s2"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    assert_eq!(info.gap_s, None);
    h.close(serde_json::json!({})).await.unwrap();
    // The same session reopened sees its own heartbeat.
    let (h, info) = open_with(d.path(), meta("s1"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    assert_eq!(info.gap_s, Some(100.0));
    assert_eq!(info.prev_boot_id, Some(clock::boot_id()));
    h.close(serde_json::json!({})).await.unwrap();
}

/// A heartbeat comes only every `heartbeat_s`: the gap of a restart counts from the later of the
/// last heartbeat and the last line of the session (task 0331). The last line is the one with the
/// highest `seq`: after a clock step back, an idle stream keeps a later time (review 0331 G f1).
#[test]
fn restart_gap_counts_from_the_later_of_heartbeat_and_last_line() {
    let at = |s| t(2026, 3, 1, 12, 0, s);
    let hb = || Record::Heartbeat { uptime_s: 1.0 };
    let next = t(2026, 3, 1, 12, 1, 0);
    // (row, lines of run 1 in write order, time of the restart, gap)
    let rows = [
        ("last line after the heartbeat", vec![(0, hb()), (7, note("last"))], next, Some(53.0)),
        ("heartbeat after the last line (clock step back)", vec![(10, hb()), (7, note("last"))], next, Some(50.0)),
        ("lines, no heartbeat file", vec![(7, note("last"))], next, Some(53.0)),
        ("new session", vec![], next, None),
        ("clock step back: the highest seq counts", vec![(30, note("last")), (5, sample())], next, Some(55.0)),
        // Task 0506 (review 0497 r2 f1 case A): a start with a past clock gives no negative gap.
        ("restart with a clock behind the last line", vec![(0, hb()), (7, note("last"))], t(2026, 3, 1, 11, 0, 0), Some(0.0)),
    ];
    for (row, lines, restart, want) in rows {
        let d = tempfile::tempdir().unwrap();
        let mut s = SynthSession::create(d.path(), &meta("s1"), at(0)).unwrap();
        for (sec, rec) in lines {
            s.write(at(sec), vec![rec]);
        }
        let (_, info) = s.restart("r2", "b2", restart).unwrap();
        assert_eq!(info.gap_s, want, "{row}");
    }
}

#[test]
fn a_second_synth_run_has_its_own_name_and_boot_id() {
    let start = t(2026, 3, 1, 12, 0, 0);
    let hb = || vec![Record::Heartbeat { uptime_s: 1.0 }];
    // Directly after the first run, and after a long gap.
    for after in [0, 60] {
        let d = tempfile::tempdir().unwrap();
        let mut s = SynthSession::create(d.path(), &meta("s1"), start).unwrap();
        s.write(start, hb());
        let again = start + chrono::Duration::seconds(after);
        let (mut s, info) = s.restart("r2", "b2", again).unwrap();
        assert_eq!((info.gap_s, info.prev_boot_id.as_deref(), info.next_seq), (Some(after as f64), Some("synth"), 1));
        s.write(again, hb());
        let (s, info) = s.restart("r3", "b3", again).unwrap();
        assert_eq!(info.prev_boot_id.as_deref(), Some("b2"), "after {after} s");
        let runs: Vec<(String, u64)> = read::iter(s.dir(), Stream::Events).map(|e| (e.run, e.seq)).collect();
        assert_eq!(runs, [("synth".to_string(), 0), ("r2".to_string(), 1)], "after {after} s");
    }
}

#[tokio::test]
async fn bad_session_name_is_rejected() {
    let d = tempfile::tempdir().unwrap();
    let r = open(d.path(), meta("../x"), &cfg(), Live::new(), Arc::new(|| false)).await;
    assert!(r.is_err());
}

#[test]
fn stream_file_names_roundtrip() {
    let day = NaiveDate::from_ymd_opt(2026, 5, 7).unwrap();
    let n = stream_file_name(Stream::Wifi, day);
    assert_eq!(n, "wifi-20260507.jsonl");
    let f = parse_stream_file(Path::new(&format!("/x/{n}.gz"))).unwrap();
    assert_eq!((f.stream, f.day, f.gz), (Stream::Wifi, day, true));
    assert!(parse_stream_file(Path::new("/x/other-20260507.jsonl")).is_none());
    assert!(parse_stream_file(Path::new("/x/wifi-2026057.jsonl")).is_none());
}

#[tokio::test]
async fn host_stream_writes_recovers_and_reads() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 4, 1, 10, 0, 0));
    let (h, _) = open_with(d.path(), meta("sh"), &cfg(), Live::new(), hooks(clock.clone())).await.unwrap();
    h.send(Record::Host(crate::model::HostSample {
        cpu_pct: Some(22.5),
        mem_used_pct: Some(45.0),
        temp_c: Some(42.0),
        clock_synced: Some(true),
        ..Default::default()
    }));
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("sh");
    let host_file = dir.join("host-20260401.jsonl");
    assert!(host_file.exists());
    let mut extra = fs::read(&host_file).unwrap();
    extra.extend_from_slice(b"{\"v\":1,\"run\":\"x\",\"seq\":99,\"broken");
    fs::write(&host_file, &extra).unwrap();

    let (h2, info) = open_with(d.path(), meta("sh"), &cfg(), Live::new(), hooks(clock)).await.unwrap();
    assert_eq!(info.next_seq, 1);
    h2.send(Record::Host(crate::model::HostSample { cpu_pct: Some(30.0), ..Default::default() }));
    h2.close(serde_json::json!({})).await.unwrap();

    let recs: Vec<Envelope> = read::iter(&dir, Stream::Host).collect();
    assert_eq!(recs.len(), 2);
    assert!(matches!(recs[0].rec, Record::Host(ref hs) if hs.cpu_pct == Some(22.5)));
    assert!(matches!(recs[1].rec, Record::Host(ref hs) if hs.cpu_pct == Some(30.0)));
}

#[tokio::test]
async fn disk_pressure_stops_below_critical_and_recovers() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 4, 2, 10, 0, 0));
    let free = Arc::new(AtomicU64::new(u64::MAX));
    let f2 = free.clone();
    let hk = Hooks { free_space: Arc::new(move |_| Some(f2.load(Ordering::Relaxed))), ..hooks(clock) };
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("dp"), &cfg(), live, hk).await.unwrap();
    h.send(sample());
    wait_feed(&mut feed, 1).await;

    free.store(cfg().critical_free_bytes - 1, Ordering::Relaxed);
    h.send(sample());
    h.send(note("dropped below critical"));
    wait_feed(&mut feed, 2).await;

    free.store(u64::MAX, Ordering::Relaxed);
    h.send(sample());
    h.send(note("recovered"));
    wait_feed(&mut feed, 3).await;
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("dp");
    assert_eq!(read::iter(&dir, Stream::Samples).count(), 2);
    let modes: Vec<String> = read::iter(&dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::DiskPressure { mode, .. }) => Some(mode),
            _ => None,
        })
        .collect();
    assert_eq!(modes, vec!["stopped", "normal"]);
}

#[tokio::test]
async fn fs_d07_clock_going_back_does_not_rotate_backwards() {
    let d = tempfile::tempdir().unwrap();
    let clock = TestClock::at(t(2026, 1, 2, 0, 0, 1));
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (h, _) = open_with(d.path(), meta("s"), &cfg(), live.clone(), hooks(clock.clone())).await.unwrap();
    h.send(note("day2"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;

    clock.set(t(2026, 1, 1, 23, 59, 58));
    h.send(note("back"));
    h.send(sample());
    wait_feed(&mut feed, 2).await;
    h.close(serde_json::json!({})).await.unwrap();

    let dir = d.path().join("s");
    for s in ["events", "samples"] {
        assert!(dir.join(format!("{s}-20260102.jsonl")).exists(), "{s} day2 plain");
        assert!(!dir.join(format!("{s}-20260101.jsonl")).exists(), "{s} no day1 file");
        assert!(!dir.join(format!("{s}-20260101.jsonl.gz")).exists(), "{s} no day1 gz");
    }
    let texts: Vec<String> = read::iter(&dir, Stream::Events)
        .filter_map(|e| match e.rec {
            Record::Event(EventKind::Note { text }) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["day2", "back"]);
}

/// What the test of the compression order sees, in the order it happens.
#[derive(Debug, PartialEq)]
enum Step {
    /// A compression started; the value is how many run now.
    Compressing(usize),
    /// A job queued on the blocking pool behind the compressions got a thread.
    PoolFree,
}

/// A compressor that reports its start and then waits until the test releases it.
fn held_compressor(steps: mpsc::UnboundedSender<Step>, gate: std::sync::mpsc::Receiver<()>) -> CompressFn {
    let gate = Mutex::new(gate);
    let running = std::sync::atomic::AtomicUsize::new(0);
    Arc::new(move |path| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = steps.send(Step::Compressing(now));
        // An error means the test is gone (it failed): go on, so the runtime can stop.
        let _ = gate.lock().unwrap().recv();
        let res = compress::compress_file(path);
        running.fetch_sub(1, Ordering::SeqCst);
        res
    })
}

/// Task 0252: a resumed long session found many plain day files and gzipped all of them at
/// once, which loaded the measuring host.
#[test]
fn old_day_files_are_compressed_one_at_a_time() {
    // Two blocking threads: one is held inside a compression. The blocking pool is a queue, so
    // the second thread takes every compression that waits there before it takes the probe.
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().max_blocking_threads(2).build().unwrap();
    rt.block_on(async {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("s");
        fs::create_dir_all(&dir).unwrap();
        let old: Vec<PathBuf> = (1..=10).map(|day| dir.join(format!("samples-202601{day:02}.jsonl"))).collect();
        for (seq, path) in old.iter().enumerate() {
            fs::write(path, format!("{{\"v\":1,\"seq\":{seq}}}\n")).unwrap();
        }
        let (step, mut steps) = mpsc::unbounded_channel();
        let (release, gate) = std::sync::mpsc::channel();
        let hk = Hooks { compress: held_compressor(step.clone(), gate), ..hooks(TestClock::at(t(2026, 3, 1, 12, 0, 0))) };
        let c = Storage { compress_old: true, ..cfg() };
        let (h, _) = open_with(d.path(), meta("s"), &c, (), hk).await.unwrap();

        for n in 1..=old.len() {
            assert_eq!(steps.recv().await, Some(Step::Compressing(1)), "file {n}");
            let probe = step.clone();
            tokio::task::spawn_blocking(move || probe.send(Step::PoolFree));
            assert_eq!(steps.recv().await, Some(Step::PoolFree), "file {n}: a second compression runs beside it");
            release.send(()).unwrap();
        }
        h.close(serde_json::json!({})).await.unwrap();

        for path in &old {
            assert!(!path.exists(), "{path:?} is still plain");
            assert!(compress::gz_path(path).exists(), "{path:?} has no .gz");
        }
    });
}

/// A compressor that reports each file it finished.
fn reporting_compressor(done: mpsc::UnboundedSender<PathBuf>) -> CompressFn {
    Arc::new(move |path| {
        let res = compress::compress_file(path);
        let _ = done.send(path.to_path_buf());
        res
    })
}

/// Task 0256: `close` waited up to 60 s for every queued compression, longer than the stop
/// timeout of the service.
#[tokio::test]
async fn close_cancels_queued_compressions_and_the_next_open_does_them() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    fs::create_dir_all(&dir).unwrap();
    let old: Vec<PathBuf> = (1..=5).map(|day| dir.join(format!("samples-202601{day:02}.jsonl"))).collect();
    for (seq, path) in old.iter().enumerate() {
        fs::write(path, format!("{{\"v\":1,\"seq\":{seq}}}\n")).unwrap();
    }
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let c = Storage { compress_old: true, ..cfg() };

    let (step, mut steps) = mpsc::unbounded_channel();
    let (release, gate) = std::sync::mpsc::channel();
    let hk = Hooks { compress: held_compressor(step, gate), ..hooks(clock.clone()) };
    let (h, _) = open_with(d.path(), meta("s"), &c, (), hk).await.unwrap();
    assert_eq!(steps.recv().await, Some(Step::Compressing(1)));

    // The summary is on disk: the writer handles the close now, the first file is still held.
    let closing = tokio::spawn(h.close(serde_json::json!({})));
    while !dir.join(SUMMARY_FILE).exists() && !closing.is_finished() {
        tokio::task::yield_now().await;
    }
    release.send(()).unwrap();
    drop(release); // any further compression runs through, so a waiting `close` cannot hang
    closing.await.unwrap().unwrap();

    assert!(compress::gz_path(&old[0]).exists(), "close did not wait for the running compression");
    let plain: Vec<&PathBuf> = old.iter().filter(|p| p.exists()).collect();
    assert_eq!(plain, old[1..].iter().collect::<Vec<_>>(), "close compressed queued files");

    let (done, mut finished) = mpsc::unbounded_channel();
    let hk = Hooks { compress: reporting_compressor(done), ..hooks(clock) };
    let (h, _) = open_with(d.path(), meta("s"), &c, (), hk).await.unwrap();
    for path in &old[1..] {
        assert_eq!(finished.recv().await.as_ref(), Some(path));
    }
    h.close(serde_json::json!({})).await.unwrap();
    for path in &old {
        assert!(!path.exists() && compress::gz_path(path).exists(), "{path:?} is not compressed");
    }
}

/// What one compressor of the reopen test reached.
#[derive(Debug, PartialEq)]
enum Reached {
    At(PathBuf, compress::Stage),
    /// The compression ended; true when it succeeded.
    Done(PathBuf, bool),
}

/// A compressor that holds the compression of `held` at `stage` until the test drops or uses
/// the sender of `gate`, and reports what it reached.
fn staged_compressor(
    held: PathBuf,
    stage: compress::Stage,
    reached: mpsc::UnboundedSender<Reached>,
    gate: std::sync::mpsc::Receiver<()>,
) -> CompressFn {
    let gate = Mutex::new(gate);
    Arc::new(move |path| {
        let res = compress::compress_observed(path, &|at| {
            if at == stage && path == held {
                let _ = reached.send(Reached::At(path.to_path_buf(), at));
                // An error means the test released it for good.
                let _ = gate.lock().unwrap().recv();
            }
        });
        let _ = reached.send(Reached::Done(path.to_path_buf(), res.is_ok()));
        res
    })
}

/// Every representation of the day file `path` holds exactly `content`.
fn assert_day_file_complete(path: &Path, content: &str) {
    let gz = compress::gz_path(path);
    assert!(path.exists() || gz.exists(), "{path:?}: the day is gone");
    if path.exists() {
        assert_eq!(fs::read_to_string(path).unwrap(), content, "{path:?}");
    }
    if gz.exists() {
        let mut s = String::new();
        let read = std::io::Read::read_to_string(&mut flate2::read::MultiGzDecoder::new(File::open(&gz).unwrap()), &mut s);
        assert!(read.is_ok() && s == content, "{gz:?} is damaged: {read:?}, {} of {} bytes", s.len(), content.len());
    }
}

/// Task 0259: `close` gives up after its time limit while a compression still runs. A new open
/// of the session then compressed the same file through the same temporary file.
#[tokio::test]
async fn reopen_during_a_compression_that_outlived_close_loses_no_day() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s");
    fs::create_dir_all(&dir).unwrap();
    let content = |seq: u64| format!("{{\"v\":1,\"seq\":{seq}}}\n");
    let old: Vec<PathBuf> = (1..=2).map(|day| dir.join(format!("samples-202601{day:02}.jsonl"))).collect();
    for (seq, path) in old.iter().enumerate() {
        fs::write(path, content(seq as u64)).unwrap();
    }
    let clock = TestClock::at(t(2026, 3, 1, 12, 0, 0));
    let c = Storage { compress_old: true, ..cfg() };

    // The first store: its compression has a complete temporary file and does not go on.
    let (reached, mut first) = mpsc::unbounded_channel();
    let (release_first, gate) = std::sync::mpsc::channel();
    let hk = Hooks {
        compress: staged_compressor(old[0].clone(), compress::Stage::Written, reached, gate),
        close_wait: Duration::ZERO,
        ..hooks(clock.clone())
    };
    let (h, _) = open_with(d.path(), meta("s"), &c, (), hk).await.unwrap();
    assert_eq!(first.recv().await, Some(Reached::At(old[0].clone(), compress::Stage::Written)));
    h.close(serde_json::json!({})).await.unwrap();

    // The second store: would hold a compression of the same file at an empty temporary file.
    let (reached, mut second) = mpsc::unbounded_channel();
    let (release_second, gate) = std::sync::mpsc::channel();
    let hk = Hooks { compress: staged_compressor(old[0].clone(), compress::Stage::Created, reached, gate), ..hooks(clock) };
    let (h, _) = open_with(d.path(), meta("s"), &c, (), hk).await.unwrap();
    // Either it holds the first file, or it left that file alone and finished the second one.
    let mut last = second.recv().await;

    release_first.send(()).unwrap();
    let first_done = first.recv().await;
    drop(release_second);
    let second_file_done = Some(Reached::Done(old[1].clone(), true));
    while last != second_file_done {
        last = second.recv().await;
        assert!(last.is_some(), "the second store did not compress {:?}", old[1]);
    }
    h.close(serde_json::json!({})).await.unwrap();

    for (seq, path) in old.iter().enumerate() {
        assert_day_file_complete(path, &content(seq as u64));
    }
    assert_eq!(first_done, Some(Reached::Done(old[0].clone(), true)), "the running compression failed");
    let temps: Vec<PathBuf> =
        fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "tmp")).collect();
    assert_eq!(temps, Vec::<PathBuf>::new(), "temporary files are left");
}

/// `set_targets` twice in a row, then close: `meta.json` has both paths, and a field and a path that
/// this value does not have stay (task 0446).
#[tokio::test]
async fn the_newest_targets_reach_meta_json_and_nothing_stored_is_removed() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("s1");
    fs::create_dir_all(&dir).unwrap();
    let mut stored = serde_json::to_value(synth::meta("s1", Utc::now())).unwrap();
    stored["from_a_newer_version"] = serde_json::json!(true);
    stored["targets"] = serde_json::json!([{"iface": "usb0", "role": "ethernet", "subnet": "198.51.100.0/24"}]);
    fs::write(dir.join(META_FILE), serde_json::to_vec(&stored).unwrap()).unwrap();

    let (store, _) = open(d.path(), synth::meta("s1", Utc::now()), &Storage::default(), (), Arc::new(|| false)).await.unwrap();
    let target = |iface: &str, mac: &str| -> PathTarget {
        serde_json::from_value(serde_json::json!({"iface": iface, "role": "ethernet", "gateway_mac": mac})).unwrap()
    };
    store.set_targets(vec![target("eth0", "02:00:00:00:00:01")]);
    store.set_targets(vec![target("eth0", "02:00:00:00:00:01"), target("eth1", "02:00:00:00:00:02")]);
    store.close(serde_json::json!({})).await.unwrap();

    let new: serde_json::Value = read::read_json_file(&dir.join(META_FILE)).unwrap();
    let ifaces: Vec<&str> = new["targets"].as_array().unwrap().iter().filter_map(|t| t["iface"].as_str()).collect();
    assert_eq!(ifaces, ["usb0", "eth0", "eth1"]);
    assert_eq!(new["targets"][2]["gateway_mac"], "02:00:00:00:00:02");
    assert_eq!(new["from_a_newer_version"], true);
}

//! Task 0326 round 2b reject (d), review r1 f2/f3: the run loop makes no host-late tick while the
//! heavy queue rebuilds the analysis window of a multi-day session, and the rebuild runs on the
//! thread of the queue, not on the thread of the request (ADR 0013 D5 rules 8 and 9).
//!
//! Task 0832: a host that stops (a paused virtual machine) also makes a late tick. Threads beside
//! the run loop ([`Witness`]) see such a stop; [`judge`] tells it from a tick that we made late.

use crate::config::{Config, IfaceConfig};
use crate::model::{Envelope, IfaceRole, LinkState, PathState, Record, SCHEMA_VERSION, Stream};
use crate::{RunOpts, control, heavy_queue, live::Live, store};
use chrono::{DateTime, Duration as Dur, NaiveDate, Utc};
use lw_core::classify::{Late, LateTrack, limits::OVERRUN_PERIODS};
use lw_session::windowed::WindowedSession;
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

/// Days of the synthetic session that the window rebuild reads (2 paths, 1 s ticks).
const DAYS: i64 = 2;
/// The tick of the run loop in seconds (the default of `probe_ms`).
const TICK_S: f64 = 1.0;
/// The fewest ticks that must start while the rebuild runs. With fewer the test proves nothing.
const MIN_TICKS_IN_REBUILD: usize = 5;
/// The nap of a witness thread: short against the half tick that makes a tick late.
const NAP: Duration = Duration::from_millis(20);

/// A time from the first moment to the second.
type Span = (DateTime<Utc>, DateTime<Utc>);

fn config(data_dir: &Path) -> Config {
    let mut cfg = Config {
        data_dir: data_dir.to_path_buf(),
        interfaces: vec![IfaceConfig { name: "lo".into(), role: Some(IfaceRole::Ethernet) }],
        ..Default::default()
    };
    cfg.targets.isp_hop_auto = false;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = vec![Ipv4Addr::LOCALHOST.into()];
    (cfg.speed.enabled, cfg.router.enabled, cfg.web.enabled) = (false, false, false);
    (cfg.intervals.scan_s, cfg.intervals.host_s) = (0, 0);
    cfg.storage.retention.max_age_days = 30;
    cfg
}

/// Waits for `n` more samples on the live feed.
async fn samples(feed: &mut broadcast::Receiver<Arc<Envelope>>, n: usize) {
    let mut got = 0;
    let wait = async {
        while got < n {
            match feed.recv().await {
                Ok(env) if matches!(env.rec, Record::Sample(_)) => got += 1,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("the feed closed"),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(30), wait).await.expect("no samples");
}

fn sample(iface: &str, role: IfaceRole, bad: bool) -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": iface, "role": role, "link": link,
        "gw": {"ok": !bad, "rtt_ms": 2.0}, "net": {"ok": if bad { 0 } else { 3 }, "of": 3, "rtt_ms": 15.0},
        "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// A session of [`DAYS`] days in the stored format: Wi-Fi and Ethernet every second, the Wi-Fi
/// path down for 20 s in each hour. Ends at the start of `today`.
fn synthetic_session(data: &Path, today: NaiveDate) -> PathBuf {
    let start: DateTime<Utc> = (today - Dur::days(DAYS)).and_hms_opt(0, 0, 0).unwrap().and_utc();
    let dir = data.join("synthetic");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({"v": 1, "session": "synthetic", "started": start, "host": "synth", "version": "0.0.0", "config": {}});
    std::fs::write(dir.join(store::META_FILE), meta.to_string()).unwrap();
    let mut seq = 0;
    for day in 0..DAYS {
        let d = (start + Dur::days(day)).date_naive();
        let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(store::stream_file_name(Stream::Samples, d))).unwrap());
        for s in day * 86_400..(day + 1) * 86_400 {
            let ts = start + Dur::seconds(s);
            for rec in [sample("wlo1", IfaceRole::Wifi, s % 3600 < 20), sample("eth0", IfaceRole::Ethernet, false)] {
                seq += 1;
                let env = Envelope { v: SCHEMA_VERSION, run: "synth".into(), seq, ts, mono_ns: 0, rec };
                writeln!(out, "{}", serde_json::to_string(&env).unwrap()).unwrap();
            }
        }
        out.flush().unwrap();
    }
    dir
}

/// Threads that do nothing but nap, one for each CPU. They share no lock and no thread with the run
/// loop. One nap that ends late says only that one thread waited for a CPU, as on a busy host. When
/// all of them are late at the same time, the host stopped.
///
/// Limit: they are threads of this process, so our own fault that stops every thread of the process
/// looks the same as a stop of the host.
struct Witness {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<Vec<Span>>>,
}

impl Witness {
    fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let nap = |stop: Arc<AtomicBool>| {
            move || {
                let mut naps = Vec::new();
                while !stop.load(Ordering::Relaxed) {
                    let from = Utc::now();
                    std::thread::park_timeout(NAP);
                    naps.push((from, Utc::now()));
                }
                naps
            }
        };
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = (0..cpus).map(|_| std::thread::spawn(nap(stop.clone()))).collect();
        Self { stop, threads }
    }

    /// The naps of each thread.
    fn end(self) -> Vec<Vec<Span>> {
        self.stop.store(true, Ordering::Relaxed);
        self.threads.into_iter().map(|t| t.join().unwrap()).collect()
    }
}

/// Who made a tick late.
#[derive(Debug, PartialEq)]
enum Tick {
    OnTime,
    /// The host ran no witness thread for these seconds after the tick was due; without them the
    /// tick is on time by the same limit.
    HostStopped(f64),
    /// The host ran a witness thread, or stopped for too short a time: our own work did it.
    Ours,
}

/// The longest time in `within` when every witness napped, over the length of one nap: a nap on
/// time is no stop.
fn host_stop(within: Span, naps: &[Vec<Span>]) -> f64 {
    assert!(!naps.is_empty(), "no witness");
    let nap = Dur::from_std(NAP).unwrap();
    let mut common = vec![within];
    for witness in naps {
        let both = |c: &Span| witness.iter().map(|n| (c.0.max(n.0), c.1.min(n.1))).filter(|s| s.1 - s.0 > nap).collect::<Vec<_>>();
        common = common.iter().flat_map(both).collect();
    }
    common.iter().map(|(from, to)| (*to - *from - nap).as_seconds_f64()).fold(0.0, f64::max)
}

/// Judges the tick that started at `t`, `gap_s` after the tick before it, by the stop of the host
/// after the tick was due. A stop before that did not delay it.
fn judge(late: Late, t: DateTime<Utc>, gap_s: Option<f64>, naps: &[Vec<Span>]) -> Tick {
    if !late.host_late() {
        return Tick::OnTime;
    }
    let limit = OVERRUN_PERIODS * TICK_S;
    // Late for another reason than its start (a long probe run): no gap that a stop can explain.
    let Some(gap) = gap_s.filter(|g| *g > limit) else { return Tick::Ours };
    let due = t - Dur::microseconds(((gap - TICK_S) * 1e6).round() as i64);
    let stopped = host_stop((due, t), naps);
    if gap - stopped <= limit { Tick::HostStopped(stopped) } else { Tick::Ours }
}

/// The start of a tick, the naps (from, to) of each witness and the verdict; times in ms.
type Row = (i64, &'static [&'static [(i64, i64)]], Tick);

fn at(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap() + Dur::milliseconds(ms)
}

/// The table of [`judge`]: the limit for "late" does not move, and a stop excuses only its own time.
#[test]
fn a_late_tick_is_ours_unless_the_host_stopped_long_enough() {
    let late = Late { overrun: true, after_long_run: false };
    // The tick before started at 0 ms, so this one was due at 1000 ms.
    let rows: [Row; 13] = [
        (1900, &[&[(0, 20), (980, 1900)]], Tick::HostStopped(0.88)),
        (1900, &[&[(980, 1000), (1000, 1020), (1880, 1900)]], Tick::Ours),
        // A busy host wakes the witness late too, but a rebuild on the tick thread takes longer.
        (11_000, &[&[(1000, 1800), (3000, 3900)]], Tick::Ours),
        // Many short waits are no stop: they do not add up.
        (1900, &[&[(900, 1200), (1200, 1500), (1500, 1800)]], Tick::Ours),
        // A stop before or after the gap does not count.
        (1900, &[&[(-2000, 20), (1890, 4000)]], Tick::Ours),
        // Not late by its start: a stop does not explain it. A nap on time is no stop.
        (1400, &[&[(980, 1400)]], Tick::Ours),
        (1501, &[&[(1000, 1020)]], Tick::Ours),
        // Review 0832 r1 f2: a stop that ended before the tick was due, then our own block.
        (1900, &[&[(30, 950)]], Tick::Ours),
        // A stop over the due time excuses only the part after it; our own block remains.
        (1900, &[&[(400, 1300)]], Tick::Ours),
        // Review 0832 r1 f1: one witness waited for a CPU, the other one ran.
        (1900, &[&[(980, 1500)], &[(980, 1000), (1000, 1020), (1020, 1040)]], Tick::Ours),
        // Both waited, but not at the same time: the host ran one of them at each moment.
        (1900, &[&[(980, 1450)], &[(1440, 1900)]], Tick::Ours),
        // The host stopped: all are late at the same time, one of them also before or after it.
        (1900, &[&[(990, 1900)], &[(700, 1850)]], Tick::HostStopped(0.83)),
        (2600, &[&[(900, 2500)], &[(910, 2600)], &[(895, 2505)]], Tick::HostStopped(1.48)),
    ];
    for (start, naps, want) in rows {
        let naps: Vec<Vec<Span>> = naps.iter().map(|w| w.iter().map(|(a, b)| (at(*a), at(*b))).collect()).collect();
        assert_eq!(judge(late, at(start), Some(start as f64 / 1000.0), &naps), want, "start {start} ms, {naps:?}");
    }
    assert_eq!(judge(Late::default(), at(1000), Some(1.0), &[]), Tick::OnTime);
    assert_eq!(judge(late, at(0), None, &[vec![(at(0), at(9000))]]), Tick::Ours, "no gap to judge");
}

/// Reads the ticks of the session in `dir`. Red for a tick that we made late, and when fewer than
/// [`MIN_TICKS_IN_REBUILD`] ticks started in `rebuild`. Returns the ticks that the host made late.
fn host_stops(dir: &Path, rebuild: Span, naps: &[Vec<Span>]) -> Vec<String> {
    let mut track = LateTrack::default();
    let (mut in_rebuild, mut stops) = (0, Vec::new());
    for env in store::read::iter(dir, Stream::Samples) {
        let Record::Sample(s) = &env.rec else { continue };
        let t = s.t.expect("a tick time");
        let (late, gap) = track.feed(s, TICK_S);
        match judge(late, t, gap, naps) {
            Tick::OnTime => {}
            Tick::HostStopped(secs) => stops.push(format!("{t} (gap {gap:?} s, the host stopped for {secs:.2} s)")),
            Tick::Ours => panic!("a host-late tick at {t} while the queue worked: gap {gap:?} s, and the host did not stop for that long"),
        }
        in_rebuild += usize::from(rebuild.0 <= t && t <= rebuild.1);
    }
    assert!(in_rebuild >= MIN_TICKS_IN_REBUILD, "only {in_rebuild} ticks started in the rebuild: it proves nothing, make DAYS larger");
    stops
}

/// [`host_stops`] on a stored session with ticks at `starts` (ms) and a
/// rebuild from 0 to 6500 ms, beside a witness that naps on time.
fn host_stops_of(starts: &[i64]) {
    let d = tempfile::tempdir().unwrap();
    let (mut out, mut last) = (String::new(), None);
    for (seq, ms) in (0u64..).zip(starts) {
        let Record::Sample(mut s) = sample("lo", IfaceRole::Ethernet, false) else { unreachable!() };
        (s.t, s.overrun) = (Some(at(*ms)), last.replace(*ms).is_some_and(|l| ms - l > 1500));
        let env = Envelope { v: SCHEMA_VERSION, run: "synth".into(), seq, ts: at(*ms), mono_ns: 0, rec: Record::Sample(s) };
        out += &(serde_json::to_string(&env).unwrap() + "\n");
    }
    std::fs::write(d.path().join(store::stream_file_name(Stream::Samples, at(0).date_naive())), out).unwrap();
    let naps = (0..400).map(|n| (at(n * 20), at((n + 1) * 20))).collect();
    host_stops(d.path(), (at(0), at(6500)), &[naps]);
}

#[test]
#[should_panic(expected = "while the queue worked")]
fn a_late_tick_that_is_ours_is_red() {
    host_stops_of(&[0, 1000, 2000, 3000, 4000, 5000, 6900]);
}

#[test]
#[should_panic(expected = "only 3 ticks started in the rebuild")]
fn a_rebuild_with_too_few_ticks_is_red() {
    host_stops_of(&[4000, 5000, 6000]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_rebuild_on_the_heavy_queue_makes_no_host_late_tick() {
    let _desk = crate::desk_lock::own_desk().await;
    let d = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let today = Utc::now().date_naive();
    let big = synthetic_session(other.path(), today);
    let witness = Witness::start();
    let live = Live::new();
    let mut feed = live.feed.subscribe();
    let (ctl, ctl_rx) = control::channel();
    let (stop_tx, stop_rx) = mpsc::channel(1);
    let run = tokio::spawn(crate::run_with(config(d.path()), RunOpts::default(), live.clone(), (ctl, ctl_rx), stop_rx, None));
    samples(&mut feed, 3).await;
    let session = live.read(|s| s.session.clone()).expect("a session").session;

    // The real caller of the web report: the window of the big session, built through the queue of
    // the process; the job notes the thread it ran on, and its start and end.
    let queue = heavy_queue::shared().unwrap();
    let (ran_tx, ran_on) = std::sync::mpsc::channel::<(Option<String>, Span)>();
    let submit: lw_session::windowed::Submit = Arc::new(move |job| {
        let ran_tx = ran_tx.clone();
        queue.submit(Box::new(move || {
            let from = Utc::now();
            job();
            let thread = std::thread::current().name().map(str::to_string);
            let _ = ran_tx.send((thread, (from, Utc::now())));
        }))
    });
    let request = tokio::task::spawn_blocking(move || {
        let mut w = WindowedSession::new(&big, 7, submit);
        w.report_at(Utc::now()).map(|r| r.episodes.len())
    });
    let episodes = tokio::time::timeout(Duration::from_secs(600), request).await.expect("the rebuild ended").unwrap().unwrap();
    let (thread, rebuild) = ran_on.recv_timeout(Duration::from_secs(30)).expect("the queue ran the rebuild");
    assert_eq!(thread.as_deref(), Some("lw-heavy"), "the window was built off the heavy queue");
    assert!(episodes >= 40, "the rebuild read the whole window: {episodes} episodes");
    samples(&mut feed, 2).await;
    stop_tx.send("test").await.unwrap();
    run.await.unwrap().unwrap();

    let stops = host_stops(&d.path().join(&session), rebuild, &witness.end());
    if !stops.is_empty() {
        eprintln!("NOT PROVED: the host stopped, so this run does not say if the rebuild makes a tick late. Late ticks: {stops:#?}");
    }
}

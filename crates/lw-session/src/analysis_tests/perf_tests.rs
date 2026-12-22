//! Cost of one full analysis of a long session. Run on purpose, one test at a time (peak memory
//! is per process, so the tests must not run in parallel; Linux only):
//! `cargo test --release perf_tests -- --ignored --nocapture --test-threads=1`
//!
//! `LINKWATCH_PERF_DIR` sets the folder for the synthetic sessions (default: the system temp
//! folder, which may be RAM on some systems).

use super::*;
use chrono::Duration;

fn env(ts: DateTime<Utc>, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec }
}

fn samp(iface: &str, role: IfaceRole, state: PathState, gw_rtt: f64) -> Record {
    let bad = matches!(state, PathState::LanDown | PathState::IspDown);
    Record::Sample(Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState::default()),
        gw: Some(if bad { ProbeResult::fail("timeout") } else { ProbeResult::ok(gw_rtt) }),
        isp: None,
        net: MultiResult { ok: if bad { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state,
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

/// Sets the peak resident memory (VmHWM) back to the current size (Linux 4.0+); no-op elsewhere.
fn reset_hwm() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// Current resident memory (VmRSS) in kB; 0 when `/proc` is missing.
fn rss_kb() -> u64 {
    proc_status_kb("VmRSS:")
}

fn proc_status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok())))
        .unwrap_or(0)
}

/// Peak resident memory (VmHWM) in kB; 0 when `/proc` is missing.
fn hwm_kb() -> u64 {
    proc_status_kb("VmHWM:")
}

/// The synthetic week: two interfaces, 1 s ticks, one 8 s Wi-Fi outage per `STEP` s (every 4th is
/// a line outage seen on both paths), roams and host alerts. `tick(i)` gives the records of second
/// `i`, in the order the monitor writes them.
struct Gen {
    wifi_bad: bool,
    /// Also write a Wi-Fi station record and a channel load record every 10 s, like the monitor.
    wifi_records: bool,
}

impl Gen {
    const STEP: i64 = 7 * 86_400 / 200;

    fn new(wifi_records: bool) -> Self {
        Self { wifi_bad: false, wifi_records }
    }

    fn tick(&mut self, i: i64) -> Vec<Record> {
        let mut out = Vec::with_capacity(6);
        let k = i / Self::STEP;
        let off = i % Self::STEP;
        let line = k % 4 == 0;
        let bad_w = (1000..1008).contains(&off);
        let bad_e = line && bad_w;
        if bad_w != self.wifi_bad {
            self.wifi_bad = bad_w;
            let (from, to) = if bad_w { (PathState::Ok, PathState::LanDown) } else { (PathState::LanDown, PathState::Ok) };
            out.push(Record::Event(EventKind::StateChange { iface: "wlo1".into(), from, to, prev_duration_s: 1000.0 }));
        }
        let w = match (bad_w, line) {
            (true, true) => PathState::IspDown,
            (true, false) => PathState::LanDown,
            _ => PathState::Ok,
        };
        let e = if bad_e { PathState::IspDown } else { PathState::Ok };
        out.push(samp("wlo1", IfaceRole::Wifi, w, 3.0 + (i % 7) as f64));
        out.push(samp("eth0", IfaceRole::Ethernet, e, 1.0));
        if i % 10 == 0 {
            out.push(Record::Host(HostSample {
                cpu_pct: Some(10.0 + (i % 13) as f64),
                mem_used_pct: Some(40.0),
                temp_c: Some(55.0),
                ..Default::default()
            }));
            if self.wifi_records {
                out.push(Record::Wifi(WifiStation {
                    iface: "wlo1".into(),
                    connected: true,
                    bssid: Some("02:00:00:00:00:01".into()),
                    freq_mhz: Some(5180),
                    channel: Some(36),
                    signal_dbm: Some(-55 - (i % 9) as i32),
                    tx_retries: Some((i / 10) as u32),
                    ..Default::default()
                }));
                out.push(Record::ChannelLoad(ChannelLoad {
                    iface: "wlo1".into(),
                    freq_mhz: 5180,
                    busy_pct: 20.0 + (i % 11) as f64,
                    rx_pct: Some(10.0),
                    tx_pct: Some(1.0),
                    interval_ms: 10_000,
                    ..Default::default()
                }));
            }
        }
        // Roams (~1 per 20 min) and host alerts (~1 per 40 min).
        if i % 1200 == 600 {
            out.push(Record::Event(EventKind::Roam {
                iface: "wlo1".into(),
                from_bssid: Some("02:00:00:00:00:01".into()),
                to_bssid: Some("02:00:00:00:00:02".into()),
                not_before: None,
            }));
        }
        if i % 2400 == 1800 {
            out.push(Record::Event(EventKind::host_alert(HostAlertKind::HighCpu, "cpu 95%", None)));
        }
        out
    }
}

#[test]
#[ignore = "perf measurement; run explicitly"]
fn week_long_session_two_ifaces() {
    const SECS: i64 = 7 * 86_400;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let before = hwm_kb();
    let started = std::time::Instant::now();
    let mut a = Analyzer::new(Opts::default());
    let (mut samples, mut events) = (0u64, 0u64);
    let mut g = Gen::new(false);
    for i in 0..SECS {
        let t = t0 + Duration::seconds(i);
        for rec in g.tick(i) {
            match rec {
                Record::Sample(_) => samples += 1,
                Record::Event(_) => events += 1,
                _ => {}
            }
            a.push(&env(t, rec));
        }
    }
    let pushed = started.elapsed();
    let rep = a.finish(&[]);
    let total = started.elapsed();
    let after = hwm_kb();
    println!(
        "perf: {samples} samples, {events} events, {} episodes; push {:.2}s, finish {:.2}s, total {:.2}s; VmHWM before {} kB, after {} kB, delta {} kB",
        rep.episodes.len(),
        pushed.as_secs_f64(),
        (total - pushed).as_secs_f64(),
        total.as_secs_f64(),
        before,
        after,
        after.saturating_sub(before),
    );
    assert!(!rep.episodes.is_empty());
}

/// A Wi-Fi station record and a channel load record of `wlo1` at second `i` (signal and busy wobble).
fn wifi_pair(i: i64) -> [Record; 2] {
    [
        Record::Wifi(WifiStation {
            iface: "wlo1".into(),
            connected: true,
            freq_mhz: Some(5180),
            signal_dbm: Some(-55 - (i % 9) as i32),
            ..Default::default()
        }),
        Record::ChannelLoad(ChannelLoad { iface: "wlo1".into(), freq_mhz: 5180, busy_pct: 20.0 + (i % 11) as f64, ..Default::default() }),
    ]
}

/// Many events and many episodes: the episode-to-event comparison must not be O(episodes x events).
/// A Wi-Fi station and channel load record every 5 s (120 000 each): the per-episode signal and
/// busy notes must not sort all of them once per episode.
#[test]
#[ignore = "perf measurement; run explicitly"]
fn many_events_many_episodes() {
    const EPISODES: i64 = 2_000;
    const STEP: i64 = 300; // one 8 s outage per 300 s
    const SECS: i64 = EPISODES * STEP;
    const EVENT_EVERY: i64 = 12; // 50 000 events over the session
    const WIFI_EVERY: i64 = 5;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let started = std::time::Instant::now();
    let mut a = Analyzer::new(Opts::default());
    let (mut events, mut bad_prev) = (0u64, false);
    for i in 0..SECS {
        let t = t0 + Duration::seconds(i);
        let bad = (100..108).contains(&(i % STEP));
        if bad != bad_prev {
            bad_prev = bad;
            let (from, to) = if bad { (PathState::Ok, PathState::LanDown) } else { (PathState::LanDown, PathState::Ok) };
            a.push(&env(t, Record::Event(EventKind::StateChange { iface: "wlo1".into(), from, to, prev_duration_s: 100.0 })));
            events += 1;
        }
        let st = if bad { PathState::LanDown } else { PathState::Ok };
        a.push(&env(t, samp("wlo1", IfaceRole::Wifi, st, 3.0 + (i % 7) as f64)));
        if i % WIFI_EVERY == 0 {
            wifi_pair(i).into_iter().for_each(|rec| a.push(&env(t, rec)));
        }
        if i % EVENT_EVERY == 5 {
            let ev = if (i / EVENT_EVERY) % 2 == 0 {
                EventKind::Roam {
                    iface: "wlo1".into(),
                    from_bssid: Some("02:00:00:00:00:01".into()),
                    to_bssid: Some("02:00:00:00:00:02".into()),
                    not_before: None,
                }
            } else {
                EventKind::host_alert(HostAlertKind::HighCpu, "cpu 95%", None)
            };
            a.push(&env(t, Record::Event(ev)));
            events += 1;
        }
    }
    let pushed = started.elapsed();
    let rep = a.finish(&[]);
    let total = started.elapsed();
    println!(
        "perf-many: {events} events, {} episodes; push {:.2}s, finish {:.2}s, total {:.2}s",
        rep.episodes.len(),
        pushed.as_secs_f64(),
        (total - pushed).as_secs_f64(),
        total.as_secs_f64(),
    );
    assert!(rep.episodes.len() >= 1_900);
}

/// A folder for synthetic sessions, deleted at the end of the test.
fn perf_dir() -> tempfile::TempDir {
    match std::env::var_os("LINKWATCH_PERF_DIR") {
        Some(d) => tempfile::tempdir_in(d).expect("LINKWATCH_PERF_DIR is not usable"),
        None => tempfile::tempdir().expect("temp dir"),
    }
}

/// Size of the session files on disk, and how many of them are gzip.
fn disk_size(dir: &std::path::Path) -> (u64, usize, usize) {
    let (mut bytes, mut plain, mut gz) = (0, 0, 0);
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        bytes += e.metadata().map_or(0, |m| m.len());
        if e.file_name().to_string_lossy().ends_with(".gz") {
            gz += 1;
        } else if e.file_name().to_string_lossy().ends_with(".jsonl") {
            plain += 1;
        }
    }
    (bytes, plain, gz)
}

/// A 7-day, 2-interface, 1 s session in the real on-disk format (store writer: rotation and gzip
/// of closed days). Times `session::load` and the line parser alone, then `LiveSession`: the first
/// refresh and report, and one refresh and report after 5 more minutes of data. Peak memory of
/// each step (VmHWM is reset before it).
#[test]
#[ignore = "perf measurement; run explicitly"]
fn week_long_session_load_from_disk() {
    use crate::session::{LiveSession, LoadOpts};
    use crate::store::synth::{SynthSession, meta};
    const SECS: i64 = 7 * 86_400;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let d = perf_dir();
    let written = std::time::Instant::now();
    let mut s = SynthSession::create(d.path(), &meta("perf", t0), t0).unwrap();
    let mut g = Gen::new(true);
    for i in 0..SECS {
        s.write(t0 + Duration::seconds(i), g.tick(i));
    }
    s.wait_compressions();
    let dir = s.dir().to_path_buf();
    let (bytes, plain, gz) = disk_size(&dir);
    println!("perf-disk: wrote {} MB in {plain} plain and {gz} gzip files in {:.1}s", bytes / 1_000_000, written.elapsed().as_secs_f64());

    // The line parser alone: what a full load pays before the analyzer sees one line.
    reset_hwm();
    let started = std::time::Instant::now();
    let lines: u64 = Stream::ALL.iter().map(|st| crate::store::read::iter(&dir, *st).count() as u64).sum();
    println!("perf-disk: parse only: {lines} lines in {:.2}s, VmHWM {} kB", started.elapsed().as_secs_f64(), hwm_kb());

    reset_hwm();
    let (rss0, started) = (rss_kb(), std::time::Instant::now());
    let full = crate::session::load(&dir, &LoadOpts::default()).unwrap();
    println!(
        "perf-disk: session::load: {} episodes in {:.2}s; VmHWM {} kB (RSS before {rss0} kB, after {} kB)",
        full.report.episodes.len(),
        started.elapsed().as_secs_f64(),
        hwm_kb(),
        rss_kb(),
    );
    drop(full);

    // The live path: the first refresh reads everything, later ones only what is new.
    reset_hwm();
    let (rss0, started) = (rss_kb(), std::time::Instant::now());
    let mut live = LiveSession::open(&dir, LoadOpts::default()).unwrap();
    let lines = live.refresh();
    let read = started.elapsed().as_secs_f64();
    let first = live.report();
    println!(
        "perf-live: first refresh {lines} lines in {read:.2}s + report {:.2}s; VmHWM {} kB (RSS before {rss0} kB, after {} kB)",
        started.elapsed().as_secs_f64() - read,
        hwm_kb(),
        rss_kb(),
    );
    drop(first);
    for i in SECS..SECS + 300 {
        s.write(t0 + Duration::seconds(i), g.tick(i));
    }
    reset_hwm();
    let (rss0, started) = (rss_kb(), std::time::Instant::now());
    let lines = live.refresh();
    let read = started.elapsed().as_secs_f64();
    let rep = live.report();
    println!(
        "perf-live: refresh after 5 min: {lines} lines in {read:.3}s + report {:.3}s; VmHWM {} kB (RSS before {rss0} kB, after {} kB)",
        started.elapsed().as_secs_f64() - read,
        hwm_kb(),
        rss_kb(),
    );
    s.finish().unwrap();
    let again = crate::session::load(&dir, &LoadOpts::default()).unwrap();
    assert_eq!(rep.report.episodes.len(), again.report.episodes.len());
    assert!(rep.report.episodes.len() > 100);
}

/// The collector streams of tasks 0421 (rtnetlink events), 0422 (run counters, about 5.6 MB a day)
/// and 0425 (DHCP lease) at the second `i`, at their rates in the monitor; also the heartbeat
/// (every 10 s) and router (every 15 s) lines that [`Gen`] does not write (review r1 f1: a recorded
/// day has them).
fn collector_lines(i: i64) -> Vec<Record> {
    let mut out = Vec::new();
    if i % 10 == 3 {
        out.push(Record::Heartbeat { uptime_s: i as f64 });
    }
    if i % 15 == 4 {
        out.push(Record::Router(RouterSample {
            wan_status: Some("Connected".into()),
            phy_status: Some("Up".into()),
            uptime_s: Some(i as u64),
            wan_rx_mbps: Some(5.0 + (i % 17) as f64),
            wan_tx_mbps: Some(1.0),
            ..Default::default()
        }));
    }
    if i % 5 == 0 {
        let link = |iface: &str| LinkCounters {
            iface: iface.into(),
            carrier_changes: Some(2),
            rx_errors: Some(0),
            tx_errors: Some(0),
            rx_dropped: Some((i / 600) as u64),
            tx_dropped: Some(0),
            rx_crc_errors: Some(0),
            speed_mbps: Some(1000),
            duplex: Some("full".into()),
        };
        out.push(Record::Counters(RunCounters { secs: Some(5.0), links: vec![link("wlo1"), link("eth0")], ..Default::default() }));
    }
    if i % 30 == 7 {
        out.push(Record::Event(EventKind::Rtnl(RtnlEvent::new(RtnlChange::GatewayReachable, Some("eth0")))));
    }
    if i % 86_400 == 3_600 {
        let lease = DhcpLeaseEvent {
            iface: "eth0".into(),
            lease: None,
            changed: Vec::new(),
            prev_server: None,
            not_seen: Some(LeaseNotSeen::NoFile),
        };
        out.push(Record::Event(EventKind::DhcpLease(lease)));
    }
    out
}

/// Another RTT in each tick, as a real line has: 2 to 34 ms to the router, 8 ms more to the
/// internet. [`Gen`] alone has 7 different RTTs, too few to fill the lists of the analyzer.
fn vary_rtts(recs: &mut [Record], i: i64) {
    // The step is prime to the number of steps, so no RTT comes twice.
    let rtt = 2.0 + (i * 7_368_787 % 10_000_019) as f64 * 32.0 / 10_000_019.0;
    for r in recs {
        if let Record::Sample(s) = r {
            if let Some(gw) = s.gw.as_mut().filter(|g| g.ok) {
                gw.rtt_ms = Some(rtt);
            }
            s.net.rtt_ms = Some(rtt + 8.0);
        }
    }
}

/// One open analysis with its report, and its memory in kB. The memory of an analysis is free only
/// when this is dropped, so while it lives, the next open cannot use the same memory again.
struct Opened {
    _live: crate::session::LiveSession,
    _result: crate::session::SessionResult,
    lines: usize,
    episodes: usize,
    /// The size of the process (VmRSS) before the open.
    base: u64,
    /// What the process keeps more after the report than before the open.
    grown: u64,
    /// The peak (VmHWM, set to the base first).
    peak: u64,
}

/// Opens the 7-day window that ends on `today`, as the live analysis does; `None`: the whole
/// session, as without retention.
fn open_analysis(dir: &std::path::Path, today: Option<chrono::NaiveDate>) -> Opened {
    use crate::session::{LiveSession, LoadOpts, limits::ANALYSIS_WINDOW_DAYS, window::first_day};
    reset_hwm();
    let base = rss_kb();
    let mut live = LiveSession::open_from(dir, LoadOpts::default(), today.map(|t| first_day(t, ANALYSIS_WINDOW_DAYS))).unwrap();
    let lines = live.refresh();
    let result = live.report();
    let (peak, grown) = (hwm_kb(), rss_kb().saturating_sub(base));
    assert_eq!(result.report.kept_from.is_some(), today.is_some(), "{today:?}: only the window cuts the session");
    let episodes = result.report.episodes.len();
    Opened { _live: live, _result: result, lines, episodes, base, grown, peak }
}

impl Opened {
    fn print(&self, name: &str) {
        let Self { lines, episodes, base, grown, peak, .. } = self;
        println!(
            "perf-60 {name}: {lines} lines, {episodes} episodes; RSS grew by {grown} kB, VmHWM {peak} kB, {} kB above the base {base} kB",
            peak.saturating_sub(*base)
        );
    }
}

/// Opens the window of `today` again and again, and keeps each one, until two opens in a row grow
/// the process by the same amount (within 10 %). Then the memory that the writer and earlier
/// opens freed is used up, and the growth of one more open is its own cost.
fn use_up_free_memory(dir: &std::path::Path, today: chrono::NaiveDate) -> Vec<Opened> {
    const MAX_OPENS: usize = 12;
    let mut held: Vec<Opened> = Vec::new();
    while held.len() < MAX_OPENS {
        let o = open_analysis(dir, Some(today));
        o.print("B (fills free memory)");
        let steady = held.last().is_some_and(|last| last.grown > 0 && last.grown.abs_diff(o.grown) <= last.grown / 10);
        held.push(o);
        if steady {
            return held;
        }
    }
    panic!("the growth of one open is not steady after {MAX_OPENS} opens");
}

/// A second session folder with the files of the first `days` days of `src` (hard links, so no
/// copy): the session as it was at day `days`, for a window open with no writer in the process.
fn first_days(src: &std::path::Path, data: &std::path::Path, last: chrono::NaiveDate) -> std::path::PathBuf {
    let dst = data.join("perf60-at-30");
    std::fs::create_dir(&dst).unwrap();
    std::fs::copy(src.join(crate::store::META_FILE), dst.join(crate::store::META_FILE)).unwrap();
    for f in crate::store::list_stream_files(src).unwrap().into_iter().filter(|f| f.day <= last) {
        std::fs::hard_link(&f.path, dst.join(f.path.file_name().unwrap())).unwrap();
    }
    dst
}

/// The most that the whole session of 60 days may grow the process above the one of 30 days, in kB.
/// Reason: measured 42 744 kB (2026-12-22, docs/ROADMAP.md §9). With whole router records, before
/// task 0615, it was 65 644 kB, and that must fail. The limit is about the middle: 12 256 kB above
/// the first and 10 644 kB below the second; opens of equal size differed by up to about 8 000 kB in
/// that run. So a new list with 5 bytes or more per tick fails (one byte per tick of the two paths is
/// about 2 530 kB in 30 days). One list of `f32` is below the limit; `lw-core` counts the entries of
/// the lists (`the_rtt_lists_of_sixty_days_are_not_larger_than_those_of_a_week`,
/// `the_router_state_of_sixty_days_is_not_larger_than_that_of_a_week`).
const MAX_GROWTH_30_DAYS_KB: u64 = 55_000;

/// Task 0326 round 2b (ADR 0013 D5 rule 7): a continuous session of 60 days with every stream, the
/// collector streams included (about 233 000 lines a day, the size of a recorded day plus the
/// collector streams: review r1 f1), and another RTT in each tick (task 0238). The live analysis
/// reads the 7-day window only: the absolute peak memory of the process (VmHWM) stays within
/// 96 MB, and the window costs the same at day 30 and at day 60 (it does not grow with the
/// session). Prints the numbers for docs/ROADMAP.md §9.
///
/// Three phases (ROADMAP §9):
/// - A opens the window while the writer and the generator of the session live in the process, at
///   day 30, then at day 60. The bound is checked here.
/// - B opens the windows of day 30 and day 60 after the writer is gone, and compares how much each
///   open grows the resident memory. All opens stay alive ([`use_up_free_memory`]): a peak
///   (VmHWM) or a size after a dropped open says little, because the next open uses the free
///   memory again (task 0326 round 3).
/// - C opens the whole session of 30 and of 60 days, as without retention. The lists with one value
///   per minute or per poll grow with the session; [`MAX_GROWTH_30_DAYS_KB`] limits how much.
#[test]
#[ignore = "perf measurement; run explicitly (release build, a few GB of free disk)"]
fn sixty_day_continuous_session_window_memory() {
    use crate::store::synth::{SynthSession, meta};
    const BOUND_KB: u64 = 96 * 1024;
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let today = |days: i64| (t0 + Duration::days(days) - Duration::seconds(1)).date_naive();
    let d = perf_dir();
    let mut s = SynthSession::create(d.path(), &meta("perf60", t0), t0).unwrap();
    let mut g = Gen::new(true);
    for days in [30, 60] {
        for i in (days - 30) * 86_400..days * 86_400 {
            let mut recs = g.tick(i);
            vary_rtts(&mut recs, i);
            recs.extend(collector_lines(i));
            s.write(t0 + Duration::seconds(i), recs);
        }
        s.wait_compressions();
        let (bytes, plain, gz) = disk_size(s.dir());
        println!("perf-60: day {days}: {} MB on disk ({plain} plain, {gz} gzip)", bytes / 1_000_000);
        let o = open_analysis(s.dir(), Some(today(days)));
        o.print(&format!("A (writer in the process), day {days}"));
        assert!(o.peak <= BOUND_KB, "A day {days}: VmHWM {} kB; the bound is {BOUND_KB} kB", o.peak);
    }
    let dir = s.dir().to_path_buf();
    s.finish().unwrap();
    let at30 = first_days(&dir, d.path(), today(30));

    let mut held = use_up_free_memory(&dir, today(60));
    let mut open = |name: &str, dir: &std::path::Path, day: Option<i64>| -> u64 {
        let o = open_analysis(dir, day.map(today));
        o.print(name);
        let grown = o.grown;
        held.push(o);
        grown
    };
    let b30 = open("B (analysis alone), day 30", &at30, Some(30));
    let b60 = open("B (analysis alone), day 60", &dir, Some(60));
    let c30 = open("C (whole session), 30 days", &at30, None);
    let c60 = open("C (whole session), 60 days", &dir, None);
    println!("perf-60: day 60 / day 30: B {:.3}, C {:.3}", b60 as f64 / b30 as f64, c60 as f64 / c30 as f64);
    // The same window at both lengths: more than 25 % more memory at day 60 is a growth with the
    // session length.
    assert!(b30 > 0 && b60 <= b30 + b30 / 4, "window, analysis alone: day 30 grew by {b30} kB, day 60 by {b60} kB");
    assert!(
        c60 <= c30 + MAX_GROWTH_30_DAYS_KB,
        "whole session: 30 days grew by {c30} kB, 60 days by {c60} kB; at most {MAX_GROWTH_30_DAYS_KB} kB more"
    );
}

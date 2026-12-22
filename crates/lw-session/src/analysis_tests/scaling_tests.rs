//! The cost of an analysis grows with the session, not with its square (task 0175). One week with
//! many micro-drops and every record kind that the analyzer reads. The perf runs of `perf_tests`
//! measure; this test decides, in each CI run.
//!
//! Two checks:
//! - The processor time of a week against that of half a day ([`MAX_GROWTH`]). It does not depend
//!   on the speed of the host or on the other work there. Linux only.
//! - A fixed wait ([`WAIT`]), so that a much slower stage fails and does not hold the run.
//!
//! Limit: some stages compare each episode with each speed test, LAN sample, router log line or
//! named gap. A real session has few of these, so the week has few too ([`RARE_S`]). This test
//! does not see that cost.

use super::*;
use chrono::Duration;
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};

/// The tick of the session (s). A shorter tick gives more samples: too many for 5 s in a debug build.
const TICK_S: i64 = 15;
const HALF_DAY: i64 = 12 * 3600;
const WEEK: i64 = 14 * HALF_DAY;
/// Seconds between two station and channel load records of a Wi-Fi path, and between host samples.
const READING_S: i64 = 5 * TICK_S;
/// Seconds between two records of the rare kinds: speed tests, LAN and router samples, events.
const RARE_S: i64 = 42 * 3600;
/// The wait for each half of a run (the push of all records, then `finish`). A half needs 1 to 3 s
/// on an idle host, so a host that is 20 times slower still passes.
const WAIT: std::time::Duration = std::time::Duration::from_secs(60);
/// The most that the processor time may grow from half a day to a week, 14 times the data.
/// Measured: 11 to 20, also with 16 busy loops on the host; 66 when `other_wifi_notes` compares
/// each episode with each span of the other path, 460 when it compares it with each episode.
const MAX_GROWTH: f64 = 35.0;

/// What the session holds. The test uses all of it. After a failure it leaves one part out at a
/// time: the part that makes the analysis linear again names the stage.
#[derive(Clone, Copy)]
struct Parts {
    /// The second radio path is Wi-Fi. If not, it is a wired path with the same drops.
    two_wifi: bool,
    readings: bool,
    drops: bool,
}

const ALL: Parts = Parts { two_wifi: true, readings: true, drops: true };

fn start() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

fn envelope(ts: DateTime<Utc>, rec: Record) -> Envelope {
    Envelope { v: 1, run: "r".into(), seq: 0, ts, mono_ns: 0, rec }
}

/// A tick of a path: the gateway answered after `gw_ms`, or nothing answered (`None`).
fn sample(iface: &str, role: IfaceRole, gw_ms: Option<f64>) -> Envelope {
    let ok = gw_ms.is_some();
    let sample = Sample {
        v6: Default::default(),
        iface: iface.into(),
        role,
        link: Some(LinkState { present: true, up: true, carrier: true, ..Default::default() }),
        gw: Some(gw_ms.map_or_else(|| ProbeResult::fail("timeout"), ProbeResult::ok)),
        isp: None,
        net: MultiResult { ok: if ok { 3 } else { 0 }, of: 3, rtt_ms: ok.then_some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: if ok { PathState::Ok } else { PathState::LanDown },
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: (role == IfaceRole::Wifi).then_some(5180),
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    };
    envelope(start(), Record::Sample(sample))
}

/// The samples of one path. Only their time changes from tick to tick, so the test spends its time
/// in the analysis and not in building samples.
struct Path {
    good: Envelope,
    slow: Envelope,
    bad: Envelope,
}

impl Path {
    fn new(iface: &str, role: IfaceRole) -> Self {
        Self { good: sample(iface, role, Some(3.0)), slow: sample(iface, role, Some(900.0)), bad: sample(iface, role, None) }
    }
}

fn push_at(a: &mut Analyzer, e: &mut Envelope, ts: DateTime<Utc>) {
    e.ts = ts;
    a.push(e);
}

impl Parts {
    /// The analyzer after all records of a session of `len_s` seconds.
    fn analyzer(self, len_s: i64) -> Analyzer {
        let opts = Opts { tick_s: TICK_S as f64, merge_gap_s: 2 * TICK_S, micro_max_s: 2.0 * TICK_S as f64 + 0.5, ..Opts::default() };
        let mut a = Analyzer::new(opts);
        let second = if self.two_wifi { IfaceRole::Wifi } else { IfaceRole::Ethernet };
        let mut paths = [("wlo1", IfaceRole::Wifi), ("wlo2", second), ("eth0", IfaceRole::Ethernet)].map(|(n, role)| Path::new(n, role));
        for i in 0..len_s / TICK_S {
            let (s, t) = (i * TICK_S, start() + Duration::seconds(i * TICK_S));
            for (k, p) in paths.iter_mut().enumerate() {
                // One bad tick of three on each path, in turn. The time between two bad ticks is
                // longer than the merge gap, so each bad tick is an episode of its own.
                let bad = self.drops && i % 3 == k as i64;
                // One slow answer in an hour is a stall.
                let tick = if bad {
                    &mut p.bad
                } else if s % 3600 < TICK_S {
                    &mut p.slow
                } else {
                    &mut p.good
                };
                push_at(&mut a, tick, t);
                if i % 40 == 20 {
                    // The clock stepped back: this sample opens a closed minute again.
                    push_at(&mut a, &mut p.good, t - Duration::seconds(120));
                }
            }
            for rec in self.other_records(s) {
                a.push(&envelope(t, rec));
            }
        }
        a
    }

    /// The records of second `s` that are no samples.
    fn other_records(self, s: i64) -> Vec<Record> {
        let mut out = Vec::new();
        if s % READING_S == 0 {
            out.push(Record::Host(HostSample { cpu_pct: Some(9.0), clock_synced: Some(true), ..Default::default() }));
            if self.readings {
                out.extend(["wlo1", "wlo2"].into_iter().flat_map(|iface| readings(iface, s / READING_S)));
            }
        }
        if s % RARE_S == 0 {
            out.extend(rare(s));
        }
        out
    }

    /// Analyses `len_s` seconds in a thread. Each receiver gets the processor time of one half: the
    /// push of all records, then `finish` with its report.
    fn run(self, len_s: i64) -> (Receiver<u64>, Receiver<(u64, Report)>) {
        let ((ingest_tx, ingest), (finish_tx, finish)) = (channel(), channel());
        std::thread::spawn(move || {
            let t0 = cpu_ns();
            let a = self.analyzer(len_s);
            let t1 = cpu_ns();
            let _ = ingest_tx.send(t1 - t0);
            let report = a.finish(&router_log());
            let _ = finish_tx.send((cpu_ns() - t1, report));
        });
        (ingest, finish)
    }

    /// The report of a week, or the half of the run that is not linear.
    fn analyse_linear(self) -> Result<Report, NotLinear> {
        let ((ingest_1, finish_1), (ingest_14, finish_14)) = (self.run(HALF_DAY), self.run(WEEK));
        let short = wait_for(&ingest_1).ok_or(NotLinear::Ingest)?;
        let long = wait_for(&ingest_14).ok_or(NotLinear::Ingest)?;
        if grew_too_much(short, long) {
            return Err(NotLinear::Ingest);
        }
        let (short, _) = wait_for(&finish_1).ok_or(NotLinear::Finish)?;
        let (long, report) = wait_for(&finish_14).ok_or(NotLinear::Finish)?;
        if grew_too_much(short, long) { Err(NotLinear::Finish) } else { Ok(report) }
    }
}

#[derive(Debug, PartialEq)]
enum NotLinear {
    Ingest,
    Finish,
}

/// `None` when nothing came in [`WAIT`]. A panic of the thread is an error of its own, not a slow stage.
fn wait_for<T>(rx: &Receiver<T>) -> Option<T> {
    match rx.recv_timeout(WAIT) {
        Ok(v) => Some(v),
        Err(RecvTimeoutError::Timeout) => None,
        Err(RecvTimeoutError::Disconnected) => panic!("the analysis thread panicked"),
    }
}

fn grew_too_much(short_ns: u64, long_ns: u64) -> bool {
    long_ns as f64 > short_ns as f64 * MAX_GROWTH
}

/// The processor time of this thread (ns): the time in which it waits for a processor is not in
/// it. 0 outside Linux: there only [`WAIT`] decides.
fn cpu_ns() -> u64 {
    if cfg!(not(target_os = "linux")) {
        return 0;
    }
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    stat.split(' ').next().unwrap().parse().unwrap()
}

/// The signal and the channel load of a Wi-Fi path; both change from reading to reading.
fn readings(iface: &str, n: i64) -> [Record; 2] {
    let station = WifiStation {
        iface: iface.into(),
        connected: true,
        freq_mhz: Some(5180),
        channel: Some(36),
        signal_dbm: Some(-55 - (n % 9) as i32),
        power_save: Some(false),
        tx_retries: Some((n % 1000) as u32),
        ..Default::default()
    };
    let load = ChannelLoad { iface: iface.into(), freq_mhz: 5180, busy_pct: 20.0 + (n % 11) as f64, ..Default::default() };
    [Record::Wifi(station), Record::ChannelLoad(load)]
}

/// One record of each rare kind, and one event of each kind that a stage reads
/// (`ingest::keeps_event`, `HopKnown::push`, `shared_wan::add_event_key`).
fn rare(s: i64) -> Vec<Record> {
    let wlo1 = || "wlo1".to_string();
    let mut rtnl = RtnlEvent::new(RtnlChange::GatewayReachable, Some("wlo1"));
    rtnl.gateway_mac_hash = Some("aa11".into());
    let events = [
        EventKind::Start { version: "1".into(), gap_s: Some(20.0), boot_id: "b".into(), prev_boot_id: None },
        EventKind::Roam { iface: wlo1(), from_bssid: None, to_bssid: None, not_before: None },
        EventKind::ChannelChange { iface: wlo1(), from_mhz: Some(5180), to_mhz: Some(5200), not_before: None },
        EventKind::ClockJump { wall_delta_s: -120.0, mono_delta_s: 5.0 },
        EventKind::SuspendGap { secs: 20.0 },
        EventKind::DroppedRecords { count: 3 },
        EventKind::TaskRestart { task: "dns".into(), error: "e".into() },
        EventKind::Reconnect { iface: wlo1(), bssid: None, not_before: None },
        EventKind::WifiDisconnect { iface: wlo1(), bssid: None, reason_code: Some(4), reason: None, by_ap: Some(true), timed_out: false },
        EventKind::host_alert(HostAlertKind::HighCpu, "cpu 97 %", None),
        EventKind::Security { detector: "arp".into(), severity: "info".into(), iface: Some(wlo1()), detail: "d".into() },
        EventKind::LinkChange { iface: wlo1(), from: LinkState::default(), to: LinkState::default() },
        EventKind::Note { text: format!("{} {}", hop::change_note([198, 51, 100, 9].into(), None), "long note ".repeat(20_000)) },
        EventKind::Rtnl(rtnl),
        EventKind::PublicAddr(PublicAddrEvent {
            iface: wlo1(),
            source: PublicAddrSource::Stun,
            hash: "bb22".into(),
            class: PublicAddrClass::Public,
        }),
    ];
    let speed = SpeedResult { iface: "eth0".into(), bytes: 1_000_000, secs: 4.0, mbps: Some(90.0), ..Default::default() };
    let router = RouterSample { uptime_s: Some(s as u64), wan_rx_mbps: Some(5.0), ..Default::default() };
    let lan = LanSample { iface: "eth0".into(), probed: 254, ping_alive: 9, arp_alive: 12, ..Default::default() };
    events.into_iter().map(Record::Event).chain([Record::Speed(speed), Record::Router(router), Record::Lan(lan)]).collect()
}

fn router_log() -> Vec<RouterLine> {
    let line = |n| RouterLine { ts: start() + Duration::seconds(n * RARE_S), priority: "Warning".into(), text: "T3 time-out".into() };
    (0..4).map(line).collect()
}

/// Names the stage of `finish` whose cost is not linear: each session here lacks what one group of
/// stages reads.
fn slow_stage() -> &'static str {
    let without = [
        ("context::other_wifi_notes (linear with one Wi-Fi path)", Parts { two_wifi: false, ..ALL }),
        (
            "context::signal_note, context::busy_note or iface_report (linear without signal and busy values)",
            Parts { readings: false, ..ALL },
        ),
        (
            "a stage that reads the episodes: episodes, shared_wan, cross_path, facts, context, incidents (linear without drops)",
            Parts { drops: false, ..ALL },
        ),
    ];
    without
        .into_iter()
        .find_map(|(stage, parts)| parts.analyse_linear().is_ok().then_some(stage))
        .unwrap_or("a stage that reads every sample: iface_report, telemetry, observer, masking or summary")
}

/// The name of a record kind that the analyzer reads (`Ingested::push`); `None` for a kind that it
/// does not read. A new kind does not compile until it has a line here.
fn read_kind(r: &Record) -> Option<&'static str> {
    match r {
        Record::Sample(_) => Some("sample"),
        Record::Event(_) => Some("event"),
        Record::Wifi(_) => Some("wifi"),
        Record::ChannelLoad(_) => Some("channel_load"),
        Record::Speed(_) => Some("speed"),
        Record::Host(_) => Some("host"),
        Record::Router(_) => Some("router"),
        Record::Lan(_) => Some("lan"),
        Record::Survey { .. } | Record::Scan(_) | Record::Heartbeat { .. } | Record::Counters(_) | Record::Unknown => None,
    }
}

#[test]
fn the_analysis_of_a_week_with_many_drops_is_linear() {
    let first = [sample("wlo1", IfaceRole::Wifi, None).rec].into_iter().chain(ALL.other_records(0));
    let kinds: BTreeSet<_> = first.filter_map(|r| read_kind(&r)).collect();
    assert_eq!(kinds.len(), 8, "the session lacks a record kind: {kinds:?}");

    let report = match ALL.analyse_linear() {
        Ok(report) => report,
        Err(NotLinear::Ingest) => panic!("the cost is not linear in the session: stage ingest"),
        Err(NotLinear::Finish) => panic!("the cost is not linear in the session: {}", slow_stage()),
    };

    // The input is what the comments say: one episode for each bad tick, with the notes that
    // need the other Wi-Fi path.
    let ticks = WEEK / TICK_S;
    assert!(report.episodes.len() as i64 > ticks * 9 / 10, "{} episodes", report.episodes.len());
    let with_note = report.episodes.iter().filter(|e| e.context_msg.iter().any(|m| m.code == "c_other_wifi")).count();
    assert!(with_note as i64 > ticks / 2, "{with_note} episodes with the note of the other Wi-Fi");
}

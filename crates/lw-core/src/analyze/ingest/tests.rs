//! Tests of stage `ingest`.

use super::super::rtt_counts::RttCounts;
use super::*;

fn at(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
}

fn sample(iface: &str, state: PathState) -> Sample {
    Sample {
        v6: Default::default(),
        iface: iface.into(),
        role: if iface.starts_with('w') { IfaceRole::Wifi } else { IfaceRole::Ethernet },
        link: Some(LinkState { carrier: true, ..LinkState::default() }),
        gw: Some(if is_bad(state) { ProbeResult::fail("timeout") } else { ProbeResult::ok(2.0) }),
        isp: None,
        net: MultiResult { ok: if is_bad(state) { 0 } else { 3 }, of: 3, rtt_ms: Some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state,
        speedtest_active: false,
        scan_active: false,
        scan_external: None,
        overrun: false,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    }
}

fn env(run: &str, s: i64, rec: Record) -> Envelope {
    Envelope { v: 1, run: run.into(), seq: 0, ts: at(s), mono_ns: 0, rec }
}

/// Pushes one sample per second of `iface`: `state_at` gives the state of second `s`.
fn feed(d: &mut Ingested, iface: &str, secs: std::ops::Range<i64>, state_at: impl Fn(i64) -> PathState) {
    for s in secs {
        d.push(&Opts::default(), &env("r1", s, Record::Sample(sample(iface, state_at(s)))));
    }
}

#[test]
fn ticks_with_link_make_coverage_and_ticks_without_link_make_a_no_link_span() {
    let mut d = Ingested::default();
    feed(&mut d, "eth0", 0..100, |s| if (40..50).contains(&s) { PathState::LinkDown } else { PathState::Ok });
    let link = &d.ifs["eth0"].link;
    assert_eq!((link.ticks, link.no_link_ticks, link.bad_ticks), (90, 10, 0), "no-link ticks are not bad ticks");
    assert_eq!(link.coverage, [(at(0), at(40)), (at(50), at(100))], "the pause is longer than the merge gap");
    assert_eq!(link.no_link.len(), 1);
    assert_eq!((link.no_link[0].0, link.no_link[0].1), (at(40), at(50)));
    assert!(link.had_link);
    assert_eq!((d.from, d.to), (Some(at(0)), Some(at(99))));
}

#[test]
fn a_bad_run_closes_as_one_episode_after_the_merge_gap() {
    let gap = Opts::default().merge_gap_s;
    let mut d = Ingested::default();
    feed(&mut d, "eth0", 0..20, |s| if (5..8).contains(&s) { PathState::LanDown } else { PathState::Ok });
    assert_eq!(d.closed.len(), 1, "the episode closed when the gap of {gap} s passed");
    let ep = &d.closed[0];
    assert_eq!((ep.start, ep.end, ep.ticks, ep.state), (at(5), at(8), 3, PathState::LanDown));
    assert_eq!(d.ifs["eth0"].link.bad_ticks, 3);
    // A bad tick at the end stays open: it is not in the closed list yet.
    feed(&mut d, "eth0", 20..21, |_| PathState::WanDown);
    assert_eq!(d.closed.len(), 1);
}

#[test]
fn only_events_that_a_stage_reads_are_kept_and_roams_are_counted() {
    let mut d = Ingested::default();
    let roam = EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: None };
    d.push(&Opts::default(), &env("r1", 2, Record::Event(roam)));
    d.push(&Opts::default(), &env("r1", 1, Record::Event(EventKind::Note { text: "hello".into() })));
    d.push(&Opts::default(), &env("r1", 0, Record::Event(EventKind::ClockJump { wall_delta_s: 30.0, mono_delta_s: 0.0 })));
    d.seal();
    let kept: Vec<i64> = d.events.iter().map(|(t, _)| (*t - at(0)).num_seconds()).collect();
    assert_eq!(kept, [0, 2], "the note is not kept; the list is in time order");
    assert_eq!(d.ifs["wlo1"].radio.roams, 1);
}

#[test]
fn the_scan_tail_of_a_path_starts_again_in_a_new_run() {
    let mut d = Ingested::default();
    let mut scan = sample("wlo1", PathState::Ok);
    scan.scan_active = true;
    d.push(&Opts::default(), &env("r1", 0, Record::Sample(scan)));
    let a = d.ifs.get_mut("wlo1").expect("path");
    assert!(own_activity(a, "r1", at(1), &sample("wlo1", PathState::Ok), 30).0.scan_tail, "one second after the scan");
    assert!(!own_activity(a, "r2", at(2), &sample("wlo1", PathState::Ok), 30).0.scan_tail, "a new run has no scan yet");
}

#[test]
fn own_traffic_rate_uses_the_real_interval_between_two_samples() {
    // 2.6 MB is 10.4 Mbit/s over 2 s and 20.8 Mbit/s over the nominal 1 s tick; the limit is 10.
    let heavy_at = |tick_s: f64, gap_ms: i64, bytes: u64, timed: bool| {
        let opts = Opts { tick_s, ..Opts::default() };
        let mut d = Ingested::default();
        for (ms, rx) in [(0, 0), (gap_ms, bytes)] {
            let mut x = sample("wlo1", PathState::Ok);
            x.rx_delta = Some(rx);
            x.t = timed.then(|| at(0) + Duration::milliseconds(ms));
            d.push(&opts, &env("r1", ms / 1000, Record::Sample(x)));
        }
        d.ifs["wlo1"].own.self_traffic_ticks
    };
    let heavy = |gap_s: i64, bytes, timed| heavy_at(1.0, gap_s * 1000, bytes, timed);
    assert_eq!(heavy(2, 2_400_000, true), 0, "one skipped tick: 9.6 Mbit/s over 2 s");
    assert_eq!(heavy(2, 2_600_000, true), 1, "10.4 Mbit/s over 2 s is own load");
    assert_eq!(heavy(1, 1_300_000, true), 1, "10.4 Mbit/s in one tick");
    // Task 0599: the last interval that is still real time, and the first that is a clock step.
    assert_eq!(heavy(10, 10_000_000, true), 0, "8 Mbit/s over the real 10 s");
    assert_eq!(heavy(11, 10_000_000, true), 1, "11 s is a clock step: the nominal tick");
    assert_eq!(heavy(3600, 2_600_000, true), 1, "a forward clock step: the nominal tick");
    // A recording without tick times has only write times, which are late by the probe time.
    assert_eq!(heavy(2, 1_300_000, false), 1, "no tick time: the nominal tick");
    // Review 8 S1: a 5 s tick (Light profile) and two skipped ticks, with 3 ms of wake-up jitter.
    // 7 MB is 3.7 Mbit/s over the real 15.003 s, 11.2 Mbit/s over the nominal 5 s.
    assert_eq!(heavy_at(5.0, 15_003, 7_000_000, true), 0, "5 s tick, two skipped ticks: the real 15.003 s");
    assert_eq!(heavy_at(5.0, 17_600, 7_000_000, true), 1, "above 3.5 ticks: a clock step, the nominal 5 s");
}

#[test]
fn wifi_counters_add_deltas_and_take_a_reset_as_a_new_start() {
    let station = |s: i64, retries: u32| {
        let w = WifiStation { iface: "wlo1".into(), connected: true, tx_retries: Some(retries), ..WifiStation::default() };
        env("r1", s, Record::Wifi(w))
    };
    let mut d = Ingested::default();
    for (s, retries) in [(0, 100), (10, 130), (20, 5)] {
        d.push(&Opts::default(), &station(s, retries));
    }
    let c = &d.ifs["wlo1"].counters;
    assert_eq!(c.tx_retries_total, 35, "30 new retries, then the counter started again at 5");
    assert!((c.secs - 20.0).abs() < 1e-9);
}

/// One row of a table: its name, how it marks the sample, the expected count.
type Row = (&'static str, fn(&mut Sample), usize);

/// A slow answer on a good tick is a network stall, unless the slow answer can be our own doing.
/// Task 0285: a tick on which the measuring host was stalled (`overrun`) is not a network stall.
#[test]
fn a_slow_tick_is_a_network_stall_only_when_the_host_was_not_the_cause() {
    let rows: [Row; 3] = [
        ("control: gateway RTT 2500 ms", |_| {}, 1),
        ("the host was stalled in this tick", |s| s.overrun = true, 0),
        ("our own scan", |s| s.scan_active = true, 0),
    ];
    for (name, mark, stalls) in rows {
        let mut d = Ingested::default();
        for sec in 0..10 {
            let mut s = sample("wlo1", PathState::Ok);
            if sec == 5 {
                s.gw = Some(ProbeResult::ok(2500.0));
                mark(&mut s);
            }
            d.push(&Opts::default(), &env("r1", sec, Record::Sample(s)));
        }
        let st = &d.ifs["wlo1"].stall;
        assert_eq!((st.stall_events.len(), st.self_traffic_stalls), (stalls, 0), "{name}: {:?}", st.stall_events);
    }
}

/// Review 8 S3: the RTT of an overrun tick includes the measuring host's own freeze. No RTT list
/// (per hour, per band, under load) takes it, so it reaches no percentile of the report.
#[test]
fn an_overrun_tick_gives_no_rtt_to_the_percentiles() {
    // Name, overrun, during our own speed test, expected in the idle lists, in the loaded lists.
    let rows = [
        ("control: idle tick", false, false, true, false),
        ("overrun idle tick", true, false, false, false),
        ("control: tick of our own speed test", false, true, false, true),
        ("overrun tick of our own speed test", true, true, false, false),
    ];
    for (name, overrun, speed, idle, loaded) in rows {
        let mut d = Ingested::default();
        for sec in 0..10 {
            let mut s = sample("wlo1", PathState::Ok);
            s.freq_mhz = Some(5180);
            if sec == 5 {
                (s.gw, s.net.rtt_ms) = (Some(ProbeResult::ok(2500.0)), Some(2500.0));
                (s.overrun, s.speedtest_active) = (overrun, speed);
            }
            d.push(&Opts::default(), &env("r1", sec, Record::Sample(s)));
        }
        let a = &d.ifs["wlo1"];
        let has = |l: &RttCounts| l.contains(2500.0);
        let hour = (a.rtt.hour_gw.iter().any(has), a.rtt.hour_net.iter().any(has));
        assert_eq!(hour, (idle, idle), "{name}: per hour");
        let band = a.radio.bands.values().map(|b| (has(&b.gw), has(&b.net))).next();
        assert_eq!(band, Some((idle, idle)), "{name}: per band");
        assert_eq!((has(&a.rtt.loaded_gw), has(&a.rtt.loaded_net)), (loaded, loaded), "{name}: under load");
    }
}

/// Review 0304 f6, f7, f8: the tick right after a long tick (overrun, and the next tick time is
/// more than 1.5 ticks later, as after a long probe run or a freeze) counts as late in its
/// episode, is no network stall or degraded time, and gives no RTT to the percentiles (review round 3 f10). After a tick late for another cause (late start, an RTT above
/// the timeout) the next tick on the grid is not late: the late share is not doubled. Task 0357:
/// a late tick is no gateway evidence of its episode (`classify::discounted`), as live.
#[test]
fn the_tick_right_after_a_long_tick_counts_as_late() {
    // Name, tick 10 overrun, time of the next tick (s), next tick bad (else slow and degraded),
    // late ticks in the episodes, network stalls, gateway evidence ticks in the episodes.
    let rows = [
        ("long probe run, failure on time", true, 13, true, 1, 0, 0),
        ("freeze of 12 s, failure on time", true, 22, true, 1, 0, 0),
        ("late for another cause, failure on the grid", true, 11, true, 0, 0, 1),
        ("control: no late tick, failure after a gap", false, 13, true, 0, 0, 1),
        ("long probe run, slow answer on time", true, 13, false, 0, 0, 0),
        ("late for another cause, slow answer on the grid", true, 11, false, 0, 1, 0),
        ("control: no late tick, slow answer after a gap", false, 13, false, 0, 1, 0),
    ];
    for (name, late_tick, next, bad, late, stalls, evidence) in rows {
        let mut d = Ingested::default();
        let secs = (0..=10).chain(next..next + 10);
        for sec in secs {
            let state = match (sec == next, bad) {
                (true, true) => PathState::LanDown,
                (true, false) => PathState::Degraded,
                _ => PathState::Ok,
            };
            let mut s = sample("wlo1", state);
            s.t = Some(at(sec));
            s.overrun = sec == 10 && late_tick;
            if sec == next && !bad {
                s.gw = Some(ProbeResult::ok(2500.0));
            }
            d.push(&Opts::default(), &env("r1", sec, Record::Sample(s)));
        }
        let got_late: u32 = d.closed.iter().map(|e| e.flags.own.overrun).sum();
        assert_eq!(got_late, late, "{name}: late ticks in the episodes");
        assert_eq!(d.closed.len(), usize::from(bad), "{name}: episodes");
        let got_evidence: u32 = d.closed.iter().map(|e| e.flags.gateway.bad_ticks).sum();
        assert_eq!(got_evidence, evidence, "{name}: gateway evidence ticks");
        assert_eq!(d.ifs["wlo1"].stall.stalls, stalls, "{name}: network stalls");
        let slow_kept = d.ifs["wlo1"].rtt.hour_gw.iter().any(|l| l.contains(2500.0));
        assert_eq!(slow_kept, !bad && stalls == 1, "{name}: the slow RTT in the percentiles");
        assert_eq!(d.ifs["wlo1"].degraded.ticks, u64::from(!bad && stalls == 1), "{name}: degraded time");
    }
}

/// Task 0496 (ANALYSIS-MAP D6): the M4 share counts one stream per interface. Power save is on
/// for the first 600 s of an hour. The host stream reads it every 10 s over the hour; the Wi-Fi
/// station stream reads it every 30 s only while the station is up (the first 600 s). Added, the
/// two streams would give (60 + 20) / (360 + 20) = 21 %; the host stream alone gives 1/6.
/// A second interface with power save off never lowers the share of the first.
#[test]
fn the_power_save_share_counts_one_stream_per_interface() {
    let mut d = Ingested::default();
    for s in 0..3600 {
        if s % 10 == 0 {
            let ps = BTreeMap::from([("wlo1".to_string(), s < 600), ("wlan1".to_string(), false)]);
            d.push(&Opts::default(), &env("r1", s, Record::Host(HostSample { wifi_power_save: ps, ..Default::default() })));
        }
        if s % 30 == 0 && s < 600 {
            let w = WifiStation { iface: "wlo1".into(), connected: true, power_save: Some(true), ..Default::default() };
            d.push(&Opts::default(), &env("r1", s, Record::Wifi(w)));
        }
    }
    d.seal();
    assert_eq!((d.host.power_save_known, d.host.power_save_on), (360, 60));
    let ps = &d.host.power_save["wlo1"];
    assert!(ps.on_between(at(590), at(600)), "the last reading on, at 590 s");
    assert!(!ps.on_between(at(600), at(3600)), "off from 600 s");
}

/// Task 0238: with another RTT in each tick, the RTT lists of a 60-day session need the memory of
/// a 7-day one. The path has ticks in one hour of each day only: a list holds one hour of the day,
/// so more hours would fill more lists of the same size.
#[test]
fn the_rtt_lists_of_sixty_days_are_not_larger_than_those_of_a_week() {
    /// Entries that the lists have memory for: counts and buffers.
    fn entries(days: i64) -> (usize, usize) {
        let mut d = Ingested::default();
        let mut s = sample("wlo1", PathState::Ok);
        s.freq_mhz = Some(5180);
        for day in 0..days {
            for sec in 0..3600 {
                // 2 to 34 ms; the step is prime to the number of steps, so no RTT comes twice.
                let n = (day * 3600 + sec) * 7_368_787 % 10_000_019;
                let rtt = 2.0 + n as f64 * 32.0 / 10_000_019.0;
                (s.gw, s.net.rtt_ms) = (Some(ProbeResult::ok(rtt)), Some(rtt + 8.0));
                // Each second tick is one of our own speed test, so the lists under load fill too.
                s.speedtest_active = sec % 2 == 0;
                d.push(&Opts::default(), &env("r1", day * 86_400 + sec, Record::Sample(s.clone())));
            }
        }
        let a = &d.ifs["wlo1"];
        let bands = a.radio.bands.values().flat_map(|b| [&b.gw, &b.net]);
        let lists = a.rtt.hour_gw.iter().chain(&a.rtt.hour_net).chain([&a.rtt.loaded_gw, &a.rtt.loaded_net]).chain(bands);
        lists.map(RttCounts::entries).fold((0, 0), |sum, e| (sum.0 + e.0, sum.1 + e.1))
    }
    let (week, sixty) = (entries(7), entries(60));
    // Six lists have data: the router and the internet RTT of the hour, of the band and under load.
    assert_eq!(week, (6 * 4096, 6 * 1024), "7 days: 6 lists of 32 KiB and their buffers of 4 KiB");
    assert_eq!(sixty, week, "60 days");
}

/// Task 0615: with other rates and another uptime in each poll, the router state of a 60-day
/// session needs the memory of a 7-day one with the same changes: one reboot on the second day,
/// and from the third day on the WAN is down at each poll.
#[test]
fn the_router_state_of_sixty_days_is_not_larger_than_that_of_a_week() {
    const POLL_S: i64 = 15;
    const REBOOT_S: i64 = 86_400 + 7;
    fn entries(days: i64) -> [usize; 4] {
        let mut d = Ingested::default();
        for (n, s) in (0..days * 86_400).step_by(POLL_S as usize).enumerate() {
            // 1 to 101; the step is prime to the number of steps, so no rate comes twice.
            let rate = 1.0 + (n * 7_368_787 % 10_000_019) as f64 / 100_000.0;
            let r = RouterSample {
                source: Some("upnp_igd".into()),
                model: Some("Example GW".into()),
                wan_status: Some(if s < 2 * 86_400 { "Connected" } else { "Disconnected" }.into()),
                uptime_s: Some(if s < REBOOT_S { 500_000 + s } else { s - REBOOT_S } as u64),
                wan_rx_mbps: Some(rate),
                wan_rx_pps: Some(rate * 90.0),
                wan_tx_pps: Some(rate * 40.0),
                ..Default::default()
            };
            d.push(&Opts::default(), &env("r1", s, Record::Router(r)));
        }
        d.router.entries()
    }
    let (week, sixty) = (entries(7), entries(60));
    // The uptimes of 48 h, one reboot, one span, and three lists of rates with their buffers.
    assert_eq!(week, [48 * 240 + 1, 1, 1, 3 * (4096 + 1024)], "7 days");
    assert_eq!(sixty, week, "entries after 60 days and after 7 days");
}

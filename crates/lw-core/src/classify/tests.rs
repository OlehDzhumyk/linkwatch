use super::*;
use crate::model::{LinkState, MultiResult, Verdict};
use std::net::Ipv4Addr;

mod proptests;
mod unread_link;

fn cfg() -> Cfg {
    Cfg { debounce_ticks: 3, window_ticks: 10, ..Cfg::default() }
}
fn t0() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}
fn link_ok() -> LinkState {
    LinkState {
        v6: Default::default(),
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 168, 0, 5)),
        prefix_len: Some(24),
        gateway: Some(Ipv4Addr::new(192, 168, 0, 1)),
        rx_bytes: 0,
        tx_bytes: 0,
    }
}
/// The link of a sample that has one.
fn link_of(s: &mut Sample) -> &mut LinkState {
    s.link.as_mut().expect("a read link")
}
fn sample(gw: bool, isp: bool, net: u8) -> Sample {
    Sample {
        v6: Default::default(),
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: Some(link_ok()),
        gw: Some(if gw { ProbeResult::ok(3.0) } else { ProbeResult::fail("timeout") }),
        isp: Some(if isp { ProbeResult::ok(10.0) } else { ProbeResult::fail("timeout") }),
        net: MultiResult { ok: net, of: 3, rtt_ms: if net > 0 { Some(15.0) } else { None }, host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Unknown,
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

#[test]
fn a_wired_path_takes_part_only_shortly_after_it_lost_carrier() {
    let w = limits::WIRED_LINK_LOSS_WINDOW_S;
    let sec = |n: i64| t0() + chrono::Duration::seconds(n);
    // With carrier it always takes part; without carrier and never seen, it never does.
    assert!(takes_part_in_verdict(IfaceRole::Ethernet, true, None, sec(0)));
    assert!(!takes_part_in_verdict(IfaceRole::Ethernet, false, None, sec(0)));
    assert!(!takes_part_in_verdict(IfaceRole::Wifi, false, None, sec(0)));
    // Wired: inside the window yes (the edge too), after it no.
    assert!(takes_part_in_verdict(IfaceRole::Ethernet, false, Some(sec(0)), sec(w)));
    assert!(!takes_part_in_verdict(IfaceRole::Ethernet, false, Some(sec(0)), sec(w + 1)));
    // Wi-Fi without carrier is a Wi-Fi failure, however long.
    assert!(takes_part_in_verdict(IfaceRole::Wifi, false, Some(sec(0)), sec(w + 600)));
}

#[test]
fn instant_states() {
    assert_eq!(instant_state(&sample(true, true, 3), true, None, true), PathState::Ok);
    assert_eq!(instant_state(&sample(false, false, 0), true, None, true), PathState::LanDown);
    assert_eq!(instant_state(&sample(true, false, 0), true, None, true), PathState::IspDown);
    assert_eq!(instant_state(&sample(true, true, 0), true, None, true), PathState::WanDown);
    assert_eq!(instant_state(&sample(true, false, 0), false, None, true), PathState::WanDown);
    // Router ignores ICMP but internet works: not an outage.
    assert_eq!(instant_state(&sample(false, true, 2), true, None, true), PathState::Ok);
    let mut s = sample(true, true, 3);
    link_of(&mut s).carrier = false;
    assert_eq!(instant_state(&s, true, None, true), PathState::LinkDown);
    let mut s = sample(true, true, 3);
    link_of(&mut s).ipv4 = None;
    assert_eq!(instant_state(&s, true, None, true), PathState::NoIp);
    assert_eq!(instant_state(&sample(true, true, 3), true, Some(&ProbeResult::fail("timeout")), true), PathState::DnsDown);
}

/// Task 0500 (ADR 0012 rule 7): a probe that failed on the host is not in the sample. With no
/// internet probe left no layer can be named; a gateway not measured is never `LanDown`. Each row:
/// gateway (`None`: not measured), internet (ok, of), TCP (ok, of), the state.
type Row = (&'static str, Option<ProbeResult>, (u8, u8), Option<(u8, u8)>, PathState);

#[test]
fn a_sample_without_an_internet_probe_is_unknown() {
    let gw = |ok: bool| Some(if ok { ProbeResult::ok(3.0) } else { ProbeResult::fail("timeout") });
    #[rustfmt::skip]
    let rows: &[Row] = &[
        ("gateway ok, every internet probe local", gw(true), (0, 0), None, PathState::Unknown),
        ("gateway times out, every internet probe local", gw(false), (0, 0), None, PathState::Unknown),
        ("gateway local, every internet probe local", None, (0, 0), None, PathState::Unknown),
        ("an old sample with no internet target and no TCP", gw(false), (0, 0), Some((0, 0)), PathState::Unknown),
        ("gateway local, internet times out: not LanDown", None, (0, 3), None, PathState::WanDown),
        ("gateway times out, internet times out: LanDown", gw(false), (0, 3), None, PathState::LanDown),
        ("internet local, TCP times out: measured by TCP", gw(true), (0, 0), Some((0, 2)), PathState::WanDown),
        ("internet local, TCP answers", gw(true), (0, 0), Some((1, 2)), PathState::Ok),
    ];
    for (name, g, (ok, of), tcp, want) in rows {
        let mut s = sample(true, true, 0);
        s.gw = g.clone();
        s.net = MultiResult { ok: *ok, of: *of, rtt_ms: None, host_ms: None };
        s.tcp = tcp.map(|(ok, of)| MultiResult { ok, of, rtt_ms: None, host_ms: None });
        assert_eq!(instant_state(&s, false, None, true), *want, "{name}");
    }
}

#[test]
fn tcp_success_counts_as_internet() {
    let mut s = sample(true, true, 0);
    s.tcp = Some(MultiResult { ok: 1, of: 2, rtt_ms: Some(20.0), host_ms: None });
    assert_eq!(instant_state(&s, true, None, true), PathState::Ok);
}

#[test]
fn debounce_requires_consecutive_ticks() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // Leaves Unknown immediately.
    let (_, tr) = c.feed(&sample(true, true, 3), true, sec(0));
    assert_eq!(tr.unwrap().to, PathState::Ok);
    // Two bad ticks then good: no transition (blip).
    assert!(c.feed(&sample(false, false, 0), true, sec(1)).1.is_none());
    assert!(c.feed(&sample(false, false, 0), true, sec(2)).1.is_none());
    assert!(c.feed(&sample(true, true, 3), true, sec(3)).1.is_none());
    assert_eq!(c.state(), PathState::Ok);
    // Three bad ticks: transition recorded at the third.
    c.feed(&sample(false, false, 0), true, sec(4));
    c.feed(&sample(false, false, 0), true, sec(5));
    let tr = c.feed(&sample(false, false, 0), true, sec(6)).1.unwrap();
    assert_eq!((tr.from, tr.to), (PathState::Ok, PathState::LanDown));
    assert!((tr.prev_duration_s - 6.0).abs() < 1e-9);
}

/// Task 0343 f3: a recovery needs `debounce_ticks` good ticks in a row; `ok` and `degraded` are
/// both good. Good ticks that switch between them (one internet target lost on every second
/// tick, at the edge of `degraded_loss_pct`) end the outage on the third good tick. Before, each
/// switch started the count again and the path stayed bad.
#[test]
fn a_recovery_counts_ok_and_degraded_ticks_together() {
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // A window of 9 good ticks that switch: 4 or 5 of them lost a target, 22 % or 28 % weighed.
    let mut c = PathClassifier::new(Cfg { window_ticks: 9, degraded_loss_pct: 25.0, ..cfg() }, t0());
    let good = |i: i64| sample(true, true, if i % 2 == 0 { 2 } else { 3 });
    for i in 0..9 {
        c.feed(&good(i), true, sec(i));
    }
    for i in 9..12 {
        c.feed(&sample(false, false, 0), true, sec(i));
    }
    assert_eq!(c.state(), PathState::LanDown);
    let insts: Vec<PathState> = (12..15).map(|i| c.feed(&good(i), true, sec(i)).0).collect();
    assert!(insts.contains(&PathState::Ok) && insts.contains(&PathState::Degraded), "precondition: the good ticks switch: {insts:?}");
    assert_eq!(c.state(), insts[2], "the third good tick ends the outage: {insts:?}");
}

#[test]
fn mixed_failures_do_not_reset_wrongly() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    c.feed(&sample(true, true, 3), true, sec(0));
    // LanDown, WanDown, LanDown: never three equal in a row -> stays Ok.
    assert!(c.feed(&sample(false, false, 0), true, sec(1)).1.is_none());
    assert!(c.feed(&sample(true, true, 0), true, sec(2)).1.is_none());
    assert!(c.feed(&sample(false, false, 0), true, sec(3)).1.is_none());
    assert_eq!(c.state(), PathState::Ok);
}

#[test]
fn fs_a08_degraded_by_loss_and_latency() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // 20 % gateway loss (2 of 10) with internet still answering => Degraded.
    for i in 0..10 {
        c.feed(&sample(i % 5 != 0, true, 3), true, sec(i));
    }
    assert_eq!(c.state(), PathState::Degraded);

    let mut c = PathClassifier::new(cfg(), t0());
    for i in 0..10 {
        let mut s = sample(true, true, 3);
        s.gw = Some(ProbeResult::ok(120.0));
        c.feed(&s, true, sec(i));
    }
    assert_eq!(c.state(), PathState::Degraded);
}

#[test]
fn single_lost_gateway_ping_is_not_degraded() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // 1 of 10 is 10 % > 2 %, but one lost probe is noise.
    for i in 0..10 {
        c.feed(&sample(i != 4, true, 3), true, sec(i));
    }
    assert_eq!(c.state(), PathState::Ok);
}

#[test]
fn fs_a07_gateway_never_answering_icmp_is_not_lan_down() {
    let s = sample(false, true, 0);
    assert_eq!(instant_state(&s, true, None, false), PathState::WanDown);
    assert_eq!(instant_state(&sample(false, false, 0), true, None, false), PathState::IspDown);
    assert_eq!(instant_state(&sample(false, false, 0), false, None, false), PathState::WanDown);
    // Internet ok: still Ok.
    assert_eq!(instant_state(&sample(false, true, 3), true, None, false), PathState::Ok);
    // Gateway answered before: a timeout is LanDown.
    assert_eq!(instant_state(&s, true, None, true), PathState::LanDown);

    // Through the classifier: no answer ever, internet outage => WanDown, never LanDown.
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    for i in 0..5 {
        c.feed(&sample(false, true, 3), true, sec(i));
    }
    for i in 5..9 {
        c.feed(&sample(false, true, 0), true, sec(i));
    }
    assert_eq!(c.state(), PathState::WanDown);

    // Once the gateway answers, a later timeout is LanDown again.
    let mut c = PathClassifier::new(cfg(), t0());
    c.feed(&sample(true, true, 3), true, sec(0));
    for i in 1..5 {
        c.feed(&sample(false, true, 0), true, sec(i));
    }
    assert_eq!(c.state(), PathState::LanDown);
}

#[test]
fn fs_c02_router_ignoring_icmp_is_not_degraded() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    for i in 0..10 {
        c.feed(&sample(false, true, 3), true, sec(i));
    }
    assert_eq!(c.state(), PathState::Ok);
}

#[test]
fn fs_b08_speedtest_ticks_ignored_for_degraded() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    for i in 0..10 {
        let mut s = sample(true, true, 3);
        s.gw = Some(ProbeResult::ok(400.0));
        s.speedtest_active = true;
        c.feed(&s, true, sec(i));
    }
    assert_eq!(c.state(), PathState::Ok);
}

#[test]
fn fs_b09_own_speed_test_or_scan_does_not_open_an_outage() {
    let mut c = PathClassifier::new(cfg(), t0());
    let sec = |n| t0() + chrono::Duration::seconds(n);
    c.feed(&sample(true, true, 3), true, sec(0));
    for i in 1..10 {
        let mut s = sample(false, false, 0);
        s.speedtest_active = i < 5;
        s.scan_active = i >= 5;
        assert!(c.feed(&s, true, sec(i)).1.is_none(), "tick {i}");
        assert!(c.own_activity(), "tick {i}: the live hold reads our own activity (task 0343)");
    }
    assert_eq!(c.state(), PathState::Ok);
    // Ticks 10..13 are the scan tail (`classify::limits::SCAN_TAIL_HOLD_S`): still no outage.
    for i in 10..13 {
        assert!(c.feed(&sample(false, false, 0), true, sec(i)).1.is_none(), "tail tick {i}");
        assert!(c.own_activity(), "tail tick {i}");
    }
    // The same failure without our own activity is an outage after the debounce.
    for i in 13..16 {
        c.feed(&sample(false, false, 0), true, sec(i));
        assert!(!c.own_activity(), "tick {i}");
    }
    assert_eq!(c.state(), PathState::LanDown);
    // An outage that is already open is not hidden by a later speed test.
    let mut s = sample(false, false, 0);
    s.speedtest_active = true;
    c.feed(&s, true, sec(16));
    assert_eq!(c.state(), PathState::LanDown);
}

/// Task 0191: the radio comes back from the off-channel scan 1-3 s after the last scan tick. A
/// failure of a debounce length (3 ticks) right after the scan (ticks 100..106) opens no outage;
/// the same failure later does. The analyzer marks the same ticks observer-caused.
#[test]
fn a_failure_in_the_scan_tail_does_not_open_an_outage() {
    for (name, first_bad, outage) in [("right after the scan", 106, false), ("control: 24 s after the scan", 130, true)] {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        for i in 0..140 {
            let bad = (first_bad..first_bad + 3).contains(&i);
            let mut s = if bad { sample(false, false, 0) } else { sample(true, true, 3) };
            s.scan_active = (100..106).contains(&i);
            c.feed(&s, true, sec(i));
            if i == first_bad + 2 {
                assert_eq!(c.state() == PathState::LanDown, outage, "{name}");
            }
        }
    }
}

#[test]
fn partial_internet_loss_weighs_half() {
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // One of three internet targets lost on every tick: net loss 100 %, weighed 50 %.
    let partial = || {
        let mut s = sample(true, true, 2);
        s.net.rtt_ms = Some(15.0);
        s
    };
    let state_with = |degraded_loss_pct: f64| {
        let mut c = PathClassifier::new(Cfg { degraded_loss_pct, ..cfg() }, t0());
        for i in 0..10 {
            c.feed(&partial(), true, sec(i));
        }
        c.state()
    };
    assert_eq!(state_with(49.0), PathState::Degraded);
    assert_eq!(state_with(50.0), PathState::Ok, "50 % weighed loss is not above a 50 % limit");
}

#[test]
fn a_window_with_too_few_counted_ticks_is_never_degraded() {
    let sec = |n| t0() + chrono::Duration::seconds(n);
    // Window of 4 ticks: below the minimum evidence, however bad the router looks.
    let mut c = PathClassifier::new(Cfg { window_ticks: 4, ..cfg() }, t0());
    for i in 0..8 {
        let mut s = sample(true, true, 3);
        s.gw = Some(ProbeResult::ok(400.0));
        c.feed(&s, true, sec(i));
    }
    assert_eq!(c.state(), PathState::Ok);
    // The same ticks in a window of the minimum size are degraded.
    let mut c = PathClassifier::new(Cfg { window_ticks: limits::MIN_EVIDENCE_TICKS as u32, ..cfg() }, t0());
    for i in 0..8 {
        let mut s = sample(true, true, 3);
        s.gw = Some(ProbeResult::ok(400.0));
        c.feed(&s, true, sec(i));
    }
    assert_eq!(c.state(), PathState::Degraded);
}

#[test]
fn two_lost_router_probes_are_enough_for_router_loss_but_one_is_not() {
    let sec = |n| t0() + chrono::Duration::seconds(n);
    let run = |lost: usize| {
        let mut c = PathClassifier::new(cfg(), t0());
        for i in 0..10usize {
            c.feed(&sample(i >= lost, true, 3), true, sec(i as i64));
        }
        c.state()
    };
    assert_eq!(run(limits::MIN_LOST_GW_PROBES - 1), PathState::Ok);
    assert_eq!(run(limits::MIN_LOST_GW_PROBES), PathState::Degraded);
}

/// The verdict of paths whose every bad tick had a router answer.
fn proven(states: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
    let paths: Vec<VerdictPath> = states.iter().map(|(r, s)| VerdictPath { gateway: FULL, ..VerdictPath::new(*r, *s) }).collect();
    verdict_of(&paths, isp_known)
}

/// The router and the ISP hop answered in each of 60 bad ticks (`isp_down` reads only the router).
const FULL: GatewayEvidence = GatewayEvidence { bad_ticks: 60, answered: 60, hop_answered: 60, ..GatewayEvidence::NONE };

#[test]
fn verdicts() {
    use IfaceRole::*;
    use PathState::*;
    assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, Ok)], true), Verdict::AllOk);
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, Ok)], true), Verdict::WifiProblem);
    assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LinkDown)], true), Verdict::AllOk);
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, NoIp)], true), Verdict::SinglePath);
    assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LanDown)], true), Verdict::WiredProblem);
    assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, LinkDown)], true), Verdict::RouterProblem);
    // Wi-Fi disassociated while the cable works: a Wi-Fi problem, not all OK.
    assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, Ok)], true), Verdict::WifiProblem);
    assert_eq!(verdict(&[(Wifi, NoIp), (Ethernet, Ok)], true), Verdict::WifiProblem);
    // Cable unplugged and Wi-Fi drops: one comparable path only.
    assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, NoIp), (Ethernet, Ok)], true), Verdict::WifiProblem);
    assert_eq!(verdict(&[(Ethernet, LinkDown)], true), Verdict::Unknown);
    assert_eq!(proven(&[(Wifi, IspDown), (Ethernet, IspDown)], true), Verdict::LineProblem);
    // The ISP hop is seen down on one path: the line, whether or not the hop is known now.
    assert_eq!(proven(&[(Wifi, IspDown), (Ethernet, WanDown)], false), Verdict::LineProblem);
    // The router is unreachable over Wi-Fi but reachable over the cable: two layers.
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, IspDown)], true), Verdict::Mixed);
    assert_eq!(proven(&[(Wifi, WanDown), (Ethernet, WanDown)], true), Verdict::InternetProblem);
    // The ISP hop was never seen: beyond the router, but the line and the internet look alike.
    assert_eq!(proven(&[(Wifi, WanDown), (Ethernet, WanDown)], false), Verdict::UpstreamProblem);
    // No path proves that the router answered: the router or the connection behind it (ADR 0027).
    for isp_known in [true, false] {
        assert_eq!(verdict(&[(Wifi, WanDown), (Ethernet, IspDown)], isp_known), Verdict::RouterOrBeyond);
    }
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LanDown)], true), Verdict::RouterProblem);
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LinkDown)], true), Verdict::SinglePath);
    assert_eq!(verdict(&[(Wifi, DnsDown), (Ethernet, DnsDown)], true), Verdict::Dns);
    assert_eq!(verdict(&[(Wifi, LanDown)], true), Verdict::SinglePath);
    assert_eq!(verdict(&[(Wifi, Unknown), (Ethernet, Unknown)], true), Verdict::Unknown);
    assert_eq!(verdict(&[(Wifi, Degraded), (Ethernet, Ok)], true), Verdict::AllOk);
}

/// Verdict for every pair (Wi-Fi state, wired state). Rows: Wi-Fi state. Columns: wired state.
/// Order of both: Ok, LinkDown, NoIp, LanDown, IspDown, WanDown, DnsDown, Degraded, Unknown.
///
/// Non-obvious rows (letters: O ok, K link down, N no ip, A lan down, I isp down, W wan down,
/// D dns down, G degraded, U unknown):
/// - A wired path without link or address (K, N) is left out as "cable not plugged". With a
///   good Wi-Fi it gives `AllOk`; with a failing Wi-Fi only one comparable path is left, so
///   `SinglePath`. With an unknown Wi-Fi nothing is left: `Unknown`.
/// - Both paths without link or address (K/N with K/N): `RouterProblem` (all lost link).
/// - Wi-Fi K/N with a wired path that fails at A: every path is near the LAN: `RouterProblem`.
/// - Wi-Fi K/N with a wired I, W or D: the Wi-Fi hop and the cable fail at different layers:
///   `Mixed`. Wi-Fi without link is not the same fault as the line.
/// - A with A: both cannot reach the router: `RouterProblem`. A with I, W or D: the router
///   answers on one path only: `Mixed` (A with I was `LineProblem` before this rule).
/// - I with I, I with W: ISP hop down on at least one path, the rest beyond it: `LineProblem`.
/// - W with W: `InternetProblem` when the ISP hop is known and answers, else `UpstreamProblem`
///   (the hop was never seen, so the line and the internet cannot be told apart).
/// - I or W on both paths without the proof that the router answered: `RouterOrBeyond` (ADR 0027).
/// - D with D: `Dns`. D with I or W: IP traffic works on one path and not on the other:
///   `Mixed`.
/// - Degraded (G) is not bad: G with a bad path blames the bad role; G with G or O is `AllOk`.
/// - Unknown (U) paths are left out, like an unplugged cable: one bad path is `SinglePath`,
///   no bad path is `AllOk` (with a known path) or `Unknown` (without one).
#[test]
fn verdict_for_every_pair_of_states() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::*;
    use Verdict::{
        AllOk, Dns as DnsV, InternetProblem as Net, LineProblem as Line, Mixed, RouterProblem as Router, SinglePath as Single,
        UpstreamProblem as Up, WifiProblem as WifiV, WiredProblem as Wired,
    };
    const U: Verdict = Verdict::Unknown;
    let states = [Ok, LinkDown, NoIp, LanDown, IspDown, WanDown, DnsDown, Degraded, PathState::Unknown];
    // `W/W` is written as `Net` here and becomes `Up` when the ISP hop is unknown.
    #[rustfmt::skip]
    let table: [[Verdict; 9]; 9] = [
        //            O       K       N       A       I       W       D       G       U
        /* Wi O */ [AllOk,  AllOk,  AllOk,  Wired,  Wired,  Wired,  Wired,  AllOk,  AllOk],
        /* Wi K */ [WifiV,  Router, Router, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
        /* Wi N */ [WifiV,  Router, Router, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
        /* Wi A */ [WifiV,  Single, Single, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
        /* Wi I */ [WifiV,  Single, Single, Mixed,  Line,   Line,   Mixed,  WifiV,  Single],
        /* Wi W */ [WifiV,  Single, Single, Mixed,  Line,   Net,    Mixed,  WifiV,  Single],
        /* Wi D */ [WifiV,  Single, Single, Mixed,  Mixed,  Mixed,  DnsV,   WifiV,  Single],
        /* Wi G */ [AllOk,  AllOk,  AllOk,  Wired,  Wired,  Wired,  Wired,  AllOk,  AllOk],
        /* Wi U */ [AllOk,  U,      U,      Single, Single, Single, Single, AllOk,  U],
    ];
    for (i, wifi) in states.iter().enumerate() {
        for (j, wired) in states.iter().enumerate() {
            for isp_known in [true, false] {
                let mut want = table[i][j];
                if want == Net && !isp_known {
                    want = Up;
                }
                let pair = [(Wifi, *wifi), (Ethernet, *wired)];
                let case = format!("wifi {wifi:?}, wired {wired:?}, isp_known {isp_known}");
                let beyond = matches!(want, Line | Net | Up);
                assert_eq!(verdict(&pair, isp_known), if beyond { Verdict::RouterOrBeyond } else { want }, "{case}, no proof");
                // One path with the proof names its layer: `evidence::tests`.
                if want != Single {
                    assert_eq!(proven(&pair, isp_known), want, "{case}, proof");
                }
            }
        }
    }
}

/// ADR 0023 (task 0127): the verdict of three paths, in every order and with the ISP hop known or
/// not. A healthy third path (for example LTE) disproves a layer that all paths share, so the
/// failing roles decide: both roles give `Mixed`, one role gives the problem of that role. A third
/// path that is not comparable (unknown, or a cable without link) is no witness: the two others
/// give the verdict of a pair.
#[test]
fn three_paths_with_two_that_fail() {
    use IfaceRole::*;
    use PathState::*;
    use Verdict::{LineProblem, Mixed, WifiProblem, WiredProblem};
    #[rustfmt::skip]
    let rows = [
        // Wi-Fi and the cable fail at different layers beyond the router, the third is healthy.
        ([(Wifi, WanDown), (Ethernet, IspDown), (Other, Ok)],       Mixed),
        ([(Wifi, IspDown), (Ethernet, WanDown), (Other, Ok)],       Mixed),
        ([(Wifi, WanDown), (Ethernet, IspDown), (Other, Degraded)], Mixed),
        // The same two failures, but the third path is no witness: the line.
        ([(Wifi, WanDown), (Ethernet, IspDown), (Other, Unknown)],  LineProblem),
        ([(Wifi, WanDown), (Ethernet, IspDown), (Other, LinkDown)], LineProblem),
        // The two fail at the same layer: the healthy path still disproves that layer.
        ([(Wifi, WanDown), (Ethernet, WanDown), (Other, Ok)],       Mixed),
        ([(Wifi, IspDown), (Ethernet, IspDown), (Other, Ok)],       Mixed),
        ([(Wifi, LanDown), (Ethernet, LanDown), (Ethernet, Ok)],    Mixed),
        // Only one role fails: a problem of that role, at any layers.
        ([(Wifi, Ok), (Ethernet, WanDown), (Other, IspDown)],       WiredProblem),
        ([(Wifi, Ok), (Ethernet, LanDown), (Ethernet, WanDown)],    WiredProblem),
        ([(Wifi, WanDown), (Wifi, IspDown), (Ethernet, Ok)],        WifiProblem),
    ];
    for (paths, want) in rows {
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let paths = order.map(|i| paths[i]);
            for isp_known in [true, false] {
                assert_eq!(proven(&paths, isp_known), want, "{paths:?}, isp_known {isp_known}");
            }
        }
    }
}

/// ADR 0027: only the paths with the proof decide between the line and the internet, one counted
/// tick is enough beside another failing path, and the caller knows when a part of them has it.
#[test]
fn two_failing_paths_name_a_layer_from_the_paths_with_the_proof() {
    use PathState::{Degraded, IspDown, LanDown, Ok, WanDown};
    let ev = |bad_ticks, answered| GatewayEvidence { bad_ticks, answered, min_ticks: 3, ..GatewayEvidence::NONE };
    let own = GatewayEvidence { discounted_named_state: true, ..FULL };
    let none = GatewayEvidence::NONE;
    // (Wi-Fi, cable, verdict with the hop known, only a part has the proof)
    type Side = (PathState, GatewayEvidence);
    let filled = |answered, filled| GatewayEvidence { filled, ..ev(100, answered) };
    let hop = |answered, filled| GatewayEvidence { filled, hop_answered: 60, ..ev(100, answered) };
    let lost = |hop_answered, hop_no_result| GatewayEvidence { hop_answered, hop_no_result, ..ev(100, 100) };
    let spoke = |bad_ticks, answered| GatewayEvidence { hop_answered: answered, ..ev(bad_ticks, answered) };
    let rows: [(Side, Side, Verdict, bool); 35] = [
        ((IspDown, FULL), (IspDown, FULL), Verdict::LineProblem, false),
        ((IspDown, FULL), (IspDown, none), Verdict::LineProblem, true),
        ((IspDown, none), (WanDown, FULL), Verdict::InternetProblem, true),
        ((IspDown, FULL), (WanDown, FULL), Verdict::LineProblem, false),
        ((IspDown, none), (IspDown, none), Verdict::RouterOrBeyond, false),
        // One counted tick; the share of 95 % stays.
        ((WanDown, spoke(1, 1)), (WanDown, spoke(1, 1)), Verdict::InternetProblem, false),
        ((WanDown, spoke(100, 95)), (WanDown, spoke(100, 94)), Verdict::InternetProblem, true),
        ((WanDown, ev(100, 80)), (WanDown, ev(100, 80)), Verdict::RouterOrBeyond, false),
        // The answers of both paths together (task 0816): the paths with them name the layer.
        ((IspDown, filled(90, 10)), (IspDown, filled(90, 10)), Verdict::LineProblem, true),
        ((IspDown, filled(90, 4)), (IspDown, filled(90, 4)), Verdict::RouterOrBeyond, false),
        ((IspDown, filled(90, 5)), (IspDown, none), Verdict::LineProblem, true),
        // The hop answered on one of them; a path with the proof alone comes first.
        ((WanDown, hop(90, 10)), (IspDown, filled(90, 10)), Verdict::InternetProblem, true),
        // No result of the hop is no answer: that path says nothing about the line (review r1 f3).
        ((WanDown, filled(90, 10)), (IspDown, filled(90, 10)), Verdict::LineProblem, true),
        ((WanDown, filled(90, 10)), (WanDown, filled(90, 10)), Verdict::UpstreamProblem, true),
        // The proof together needs a path with the longest outage (review r1 f1); of two, one is enough.
        ((IspDown, GatewayEvidence { filled: 3, ..ev(3, 0) }), (IspDown, ev(300, 3)), Verdict::RouterOrBeyond, false),
        (
            (IspDown, GatewayEvidence { filled: 3, ..ev(3, 0) }),
            (IspDown, GatewayEvidence { filled: 30, ..ev(300, 270) }),
            Verdict::LineProblem,
            true,
        ),
        ((IspDown, filled(90, 5)), (IspDown, ev(100, 90)), Verdict::LineProblem, true),
        ((WanDown, filled(90, 10)), (IspDown, ev(100, 100)), Verdict::LineProblem, true),
        ((IspDown, GatewayEvidence { discounted_named_state: true, ..filled(90, 10) }), (IspDown, none), Verdict::RouterOrBeyond, false),
        // The answers of a shorter outage must be 75 % of the ticks of the longest one (task 0819).
        ((IspDown, ev(3, 3)), (IspDown, ev(300, 0)), Verdict::RouterOrBeyond, false),
        ((IspDown, ev(224, 224)), (IspDown, ev(300, 0)), Verdict::RouterOrBeyond, false),
        ((IspDown, ev(225, 225)), (IspDown, ev(300, 0)), Verdict::LineProblem, true),
        ((IspDown, ev(230, 219)), (IspDown, ev(300, 0)), Verdict::RouterOrBeyond, false),
        // The longest outage has the proof: the short one still speaks, as before.
        ((IspDown, ev(3, 3)), (WanDown, spoke(300, 300)), Verdict::LineProblem, false),
        // The longest has it only together with the short one: the layer comes from the longest.
        ((WanDown, spoke(60, 60)), (IspDown, GatewayEvidence { filled: 90, ..ev(300, 210) }), Verdict::LineProblem, true),
        ((WanDown, filled(90, 10)), (IspDown, FULL), Verdict::UpstreamProblem, true),
        // A path with the proof alone and without a result of the hop does not vote (task 0819).
        ((WanDown, ev(100, 100)), (IspDown, none), Verdict::UpstreamProblem, true),
        ((WanDown, ev(100, 100)), (IspDown, ev(100, 100)), Verdict::LineProblem, false),
        ((WanDown, ev(100, 100)), (WanDown, spoke(100, 100)), Verdict::InternetProblem, false),
        ((WanDown, lost(50, 50)), (IspDown, none), Verdict::InternetProblem, true),
        ((WanDown, lost(49, 51)), (IspDown, none), Verdict::UpstreamProblem, true),
        // Our own ticks named the state.
        ((WanDown, own), (WanDown, own), Verdict::RouterOrBeyond, false),
        // Not every path fails beyond the router: no change.
        ((WanDown, FULL), (Ok, none), Verdict::WifiProblem, false),
        ((WanDown, FULL), (Degraded, none), Verdict::WifiProblem, false),
        ((WanDown, FULL), (LanDown, none), Verdict::Mixed, false),
    ];
    for ((wifi, a), (wired, b), want, part) in rows {
        let paths = [
            VerdictPath { gateway: a, ..VerdictPath::new(IfaceRole::Wifi, wifi) },
            VerdictPath { gateway: b, ..VerdictPath::new(IfaceRole::Ethernet, wired) },
        ];
        assert_eq!((verdict_of(&paths, true), part_proven(&paths)), (want, part), "{paths:?}");
    }
    // One path alone reads only its own answers (ADR 0010, task 0816).
    let one = [VerdictPath { gateway: filled(90, 10), ..VerdictPath::new(IfaceRole::Wifi, WanDown) }];
    assert_eq!((verdict_of(&one, true), part_proven(&one)), (Verdict::SinglePath, false));
    // One path alone keeps its own minimum (ADR 0010) and is never a part.
    let one = [VerdictPath { gateway: ev(1, 1), ..VerdictPath::new(IfaceRole::Wifi, WanDown) }];
    assert_eq!((verdict_of(&one, true), part_proven(&one)), (Verdict::SinglePath, false));
}

#[test]
fn median_works() {
    assert_eq!(median(vec![]), None);
    assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), Some(2.5));
    assert_eq!(median(vec![f64::NAN, 1.0]), Some(1.0));
}

#[test]
fn fs_a05_internet_down_beyond_the_first_hop_on_both_paths_is_an_internet_problem() {
    use IfaceRole::{Ethernet, Wifi};
    assert_eq!(proven(&[(Wifi, PathState::WanDown), (Ethernet, PathState::WanDown)], true), Verdict::InternetProblem);
}

#[test]
fn fs_c01_one_internet_target_down_is_not_an_outage_but_all_down_is() {
    assert_eq!(instant_state(&sample(true, true, 2), true, None, true), PathState::Ok);
    assert_eq!(instant_state(&sample(true, true, 1), true, None, true), PathState::Ok);
    assert_eq!(instant_state(&sample(true, true, 0), true, None, true), PathState::WanDown);
}

/// Task 0299: a cable that lost link within `WIRED_LINK_LOSS_WINDOW_S` (a router crash takes both
/// paths) still takes part in the verdict. With it, one Wi-Fi path names no layer, even with full
/// gateway evidence; past the window the evidence names it.
#[test]
fn a_cable_that_just_lost_link_keeps_one_wifi_path_from_naming_a_layer() {
    let cable = VerdictPath::new(IfaceRole::Ethernet, PathState::LinkDown);
    for (state, alone) in
        [(PathState::WanDown, Verdict::InternetProblem), (PathState::IspDown, Verdict::LineProblem), (PathState::DnsDown, Verdict::Dns)]
    {
        let wifi = VerdictPath { role: IfaceRole::Wifi, state, gateway: FULL, blind: false };
        assert_eq!(verdict_of(&[wifi, cable], true), Verdict::SinglePath, "{state:?}");
        assert_eq!(verdict_of(&[wifi], true), alone, "{state:?}");
    }
}

/// Task 0357 (review 0340 neon r1 f4): the tick right after a long tick (overrun, and the next
/// tick time more than 1.5 ticks later, as after a long probe run or a freeze) is late for the
/// classifier too, as for the live hold and the analyzer. Its lost DNS query, its partial loss
/// and its failure are no network evidence. Two long ticks (at 5 s and 10 s), each followed by
/// such a tick (at 8 s and 13 s), then healthy ticks on time. Control: the same ticks after the
/// same gaps, without the long ticks, still count.
#[test]
fn the_tick_right_after_a_long_tick_is_no_network_evidence() {
    type Mark = fn(&mut Sample);
    let dns_lost: Mark = |s| s.dns = Some(ProbeResult::fail("timeout"));
    let partial_loss: Mark = |s| s.net.ok = 2;
    let wan_down: Mark = |s| s.net = MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None };
    // Name, ticks at 5 s and 10 s overrun, mark of the ticks at 8 s and 13 s, the debounced
    // failure, the most gateway evidence ticks.
    let rows: [(&str, bool, Mark, Option<PathState>, u32); 6] = [
        ("two freezes, DNS lost after each", true, dns_lost, None, 0),
        ("control: DNS lost after two gaps on time", false, dns_lost, Some(PathState::DnsDown), 28),
        ("two freezes, partial loss after each", true, partial_loss, None, 0),
        ("control: partial loss after two gaps on time", false, partial_loss, Some(PathState::Degraded), 0),
        ("two freezes, internet lost after each", true, wan_down, None, 0),
        ("control: internet lost after two gaps on time", false, wan_down, None, 2),
    ];
    let sec = |n| t0() + chrono::Duration::seconds(n);
    for (name, long, mark, want, want_evidence) in rows {
        let mut c = PathClassifier::new(cfg(), t0());
        let (mut failures, mut evidence) = (Vec::new(), 0);
        for n in (0..=5).chain(8..=10).chain(13..=40) {
            let mut s = sample(true, true, 3);
            (s.t, s.overrun) = (Some(sec(n)), long && (n == 5 || n == 10));
            if n == 0 {
                s.dns = Some(ProbeResult::ok(5.0));
            }
            if n == 8 || n == 13 {
                mark(&mut s);
            }
            if let (_, Some(t)) = c.feed(&s, true, sec(n)) {
                failures.extend((t.to != PathState::Ok).then_some(t.to));
            }
            evidence = evidence.max(c.gateway_evidence().bad_ticks);
        }
        assert_eq!(failures.first().copied(), want, "{name}: {failures:?}");
        assert_eq!(evidence, want_evidence, "{name}: gateway evidence ticks");
    }
}

/// Task 0353 (architecture review 7 f9): a late tick (`overrun`) does not enter the loss window.
/// The window of 10 ticks holds one tick with a lost internet target: 5 % weighed, not above the
/// 6 % limit. A second one gives 10 %. A late tick with a lost target adds no loss. Late ticks
/// without loss push no counted tick out: 1 lost of 7 counted ticks would weigh 7 %.
#[test]
fn a_late_tick_does_not_enter_the_loss_window() {
    // Internet targets that answer, late or not, and the ticks after the first ten.
    let rows: [(&str, u8, bool, i64, PathState); 3] = [
        ("control: a lost target on time", 2, false, 1, PathState::Degraded),
        ("a lost target on a late tick", 2, true, 1, PathState::Ok),
        ("late ticks without loss", 3, true, 3, PathState::Ok),
    ];
    for (name, answered, late, ticks, want) in rows {
        let mut c = PathClassifier::new(Cfg { degraded_loss_pct: 6.0, ..cfg() }, t0());
        let mut inst = PathState::Unknown;
        for i in 0..10 + ticks {
            let tail = i >= 10;
            let mut s = sample(
                true,
                true,
                if tail {
                    answered
                } else if i == 9 {
                    2
                } else {
                    3
                },
            );
            s.overrun = tail && late;
            inst = c.feed(&s, true, t0() + chrono::Duration::seconds(i)).0;
        }
        assert_eq!(inst, want, "{name}");
    }
}

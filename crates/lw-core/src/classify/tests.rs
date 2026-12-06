use super::*;
use crate::model::{LinkState, MultiResult};
use std::net::Ipv4Addr;

mod proptests;

fn cfg() -> Cfg {
    Cfg { debounce_ticks: 3, window_ticks: 10, ..Cfg::default() }
}
fn t0() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}
fn link_ok() -> LinkState {
    LinkState {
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
fn sample(gw: bool, isp: bool, net: u8) -> Sample {
    Sample {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: link_ok(),
        gw: Some(if gw { ProbeResult::ok(3.0) } else { ProbeResult::fail("timeout") }),
        isp: Some(if isp { ProbeResult::ok(10.0) } else { ProbeResult::fail("timeout") }),
        net: MultiResult { ok: net, of: 3, rtt_ms: if net > 0 { Some(15.0) } else { None } },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: false,
        scan_active: false,
        overrun: false,
        t: None,
        freq_mhz: None,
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
    s.link.carrier = false;
    assert_eq!(instant_state(&s, true, None, true), PathState::LinkDown);
    let mut s = sample(true, true, 3);
    s.link.ipv4 = None;
    assert_eq!(instant_state(&s, true, None, true), PathState::NoIp);
    assert_eq!(instant_state(&sample(true, true, 3), true, Some(&ProbeResult::fail("timeout")), true), PathState::DnsDown);
}

#[test]
fn tcp_success_counts_as_internet() {
    let mut s = sample(true, true, 0);
    s.tcp = Some(MultiResult { ok: 1, of: 2, rtt_ms: Some(20.0) });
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
    }
    assert_eq!(c.state(), PathState::Ok);
    // Ticks 10..13 are the scan tail (`classify::limits::SCAN_TAIL_HOLD_S`): still no outage.
    for i in 10..13 {
        assert!(c.feed(&sample(false, false, 0), true, sec(i)).1.is_none(), "tail tick {i}");
    }
    // The same failure without our own activity is an outage after the debounce.
    for i in 13..16 {
        c.feed(&sample(false, false, 0), true, sec(i));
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
    assert_eq!(verdict(&[(Wifi, IspDown), (Ethernet, IspDown)], true), Verdict::LineProblem);
    // The ISP hop is seen down on one path: the line, whether or not the hop is known now.
    assert_eq!(verdict(&[(Wifi, IspDown), (Ethernet, WanDown)], false), Verdict::LineProblem);
    // The router is unreachable over Wi-Fi but reachable over the cable: two layers.
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, IspDown)], true), Verdict::Mixed);
    assert_eq!(verdict(&[(Wifi, WanDown), (Ethernet, WanDown)], true), Verdict::InternetProblem);
    // The ISP hop was never seen: beyond the router, but the line and the internet look alike.
    assert_eq!(verdict(&[(Wifi, WanDown), (Ethernet, WanDown)], false), Verdict::UpstreamProblem);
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
                assert_eq!(
                    verdict(&[(Wifi, *wifi), (Ethernet, *wired)], isp_known),
                    want,
                    "wifi {wifi:?}, wired {wired:?}, isp_known {isp_known}"
                );
            }
        }
    }
}

#[test]
fn mixed_when_both_roles_fail_next_to_a_good_path() {
    use IfaceRole::*;
    use PathState::*;
    // Wi-Fi and one cable fail, a second cable is fine: neither role is the culprit.
    assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LanDown), (Ethernet, Ok)], true), Verdict::Mixed);
    // Only the cables fail while Wi-Fi is fine: still a wired problem.
    assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LanDown), (Ethernet, WanDown)], true), Verdict::WiredProblem);
}

/// A path-only DNS failure compares paths only when they asked the same server (task 0303).
/// Case A: `wlo1` asks its own dead server, `eth0` the global one, which works. Case B: the
/// rotation gave Wi-Fi server B (dead) and Ethernet server A in the same tick. In both cases the
/// server failed, not the Wi-Fi hop.
#[test]
fn a_dns_failure_on_one_path_names_no_path_when_the_other_path_asked_another_server() {
    use IfaceRole::{Ethernet, Wifi};
    use PathState::{DnsDown, Ok};
    let srv = |last: u8| Some(Ipv4Addr::new(192, 0, 2, last));
    let p = |role, state, dns_server| PathView { role, state, dns_server };
    // (paths, verdict)
    let rows = [
        // Case A: per-link server of Wi-Fi dead, global server of Ethernet works.
        (vec![p(Wifi, DnsDown, srv(1)), p(Ethernet, Ok, srv(53))], Verdict::Dns),
        // Case B: Wi-Fi asked B (dead), Ethernet asked A.
        (vec![p(Wifi, DnsDown, srv(2)), p(Ethernet, Ok, srv(1))], Verdict::Dns),
        (vec![p(Wifi, Ok, srv(1)), p(Ethernet, DnsDown, srv(2))], Verdict::Dns),
        // The same server: the path is to blame.
        (vec![p(Wifi, DnsDown, srv(1)), p(Ethernet, Ok, srv(1))], Verdict::WifiProblem),
        // Server not known (an older session): as before.
        (vec![p(Wifi, DnsDown, None), p(Ethernet, Ok, srv(1))], Verdict::WifiProblem),
        // A failure below DNS is not masked by the server.
        (vec![p(Wifi, PathState::LanDown, srv(1)), p(Ethernet, Ok, srv(2))], Verdict::WifiProblem),
    ];
    for (paths, want) in rows {
        assert_eq!(verdict_with_dns(&paths, true), want, "{paths:?}");
    }
}

/// Case A from samples, as the live loop feeds them: every tick has a DNS query; `wlo1` asks
/// `wifi_srv` and gets no answer, `eth0` asks `192.0.2.53` and gets one.
fn case_a_verdict(wifi_srv: u8) -> Verdict {
    let srv = |last: u8| Ipv4Addr::new(192, 0, 2, last);
    let (mut wifi, mut wired) = (PathClassifier::new(cfg(), t0()), PathClassifier::new(cfg(), t0()));
    for i in 0..6 {
        let at = t0() + chrono::Duration::seconds(i);
        let mut w = sample(true, true, 3);
        w.dns = Some(ProbeResult::fail("timeout").from_server(srv(wifi_srv)));
        let mut e = Sample { iface: "eth0".into(), role: IfaceRole::Ethernet, ..sample(true, true, 3) };
        e.dns = Some(ProbeResult::ok(9.0).from_server(srv(53)));
        wifi.feed(&w, true, at);
        wired.feed(&e, true, at);
    }
    assert_eq!(wifi.state(), PathState::DnsDown);
    let paths = [&(IfaceRole::Wifi, &wifi), &(IfaceRole::Ethernet, &wired)].map(|(role, c)| PathView {
        role: *role,
        state: c.state(),
        dns_server: c.dns_server(),
    });
    verdict_with_dns(&paths, true)
}

#[test]
fn the_server_of_each_dns_result_reaches_the_verdict() {
    assert_eq!(case_a_verdict(1), Verdict::Dns, "Wi-Fi asked another, dead server");
    assert_eq!(case_a_verdict(53), Verdict::WifiProblem, "the same server: Wi-Fi is to blame");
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
    assert_eq!(verdict(&[(Wifi, PathState::WanDown), (Ethernet, PathState::WanDown)], true), Verdict::InternetProblem);
}

#[test]
fn fs_c01_one_internet_target_down_is_not_an_outage_but_all_down_is() {
    assert_eq!(instant_state(&sample(true, true, 2), true, None, true), PathState::Ok);
    assert_eq!(instant_state(&sample(true, true, 1), true, None, true), PathState::Ok);
    assert_eq!(instant_state(&sample(true, true, 0), true, None, true), PathState::WanDown);
}

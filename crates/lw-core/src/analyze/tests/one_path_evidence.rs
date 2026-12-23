//! One Wi-Fi path (task 0300, ADR 0010): the live verdict and the analyzer name a layer only with
//! the gateway evidence of the episode, by one rule. The same samples go through the live path
//! classifier (states and live verdict) and through the analyzer (episode cause). With a weak
//! radio, the episode that proves its layer is not blinded; the one that does not stays blinded.

use super::*;
use crate::analyze::attribution::{Attribution, Element};
use crate::classify::{GatewayEvidence, PathClassifier, VerdictPath, verdict_of};
use crate::model::WifiStation;
use std::net::Ipv4Addr;

/// What answered in one tick of `wlo1`.
#[derive(Clone, Copy)]
pub(super) struct Tick {
    pub(super) gw: bool,
    pub(super) isp: bool,
    pub(super) net: bool,
}

pub(super) const FINE: Tick = Tick { gw: true, isp: true, net: true };

pub(super) fn sample(t: Tick) -> Sample {
    let link = LinkState {
        v6: Default::default(),
        present: true,
        up: true,
        carrier: true,
        ipv4: Some(Ipv4Addr::new(192, 0, 2, 20)),
        prefix_len: Some(24),
        gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
        rx_bytes: 0,
        tx_bytes: 0,
    };
    let probe = |ok: bool, rtt: f64| if ok { ProbeResult::ok(rtt) } else { ProbeResult::fail("timeout") };
    Sample {
        v6: Default::default(),
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link: Some(link),
        gw: Some(probe(t.gw, 4.0)),
        isp: Some(probe(t.isp, 9.0)),
        net: MultiResult { ok: if t.net { 3 } else { 0 }, of: 3, rtt_ms: t.net.then_some(15.0), host_ms: None },
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        state: PathState::Unknown,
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
    }
}

/// What a run of `secs` ticks gives: the live verdict and the live gateway evidence at the last
/// bad tick, and the analyzer's last episode (its state, cause, attribution and blinded elements).
struct Outcome {
    live: Verdict,
    gateway: GatewayEvidence,
    state: PathState,
    cause: Verdict,
    attribution: Attribution,
    blinded: Vec<Element>,
}

/// Runs `secs` one-second ticks of `wlo1` through the live classifier and the analyzer.
fn run(secs: i64, tick: impl Fn(i64) -> Tick) -> Outcome {
    run_at(secs, None, tick)
}

/// As [`run`], with a Wi-Fi station record of `signal_dbm` every 10 s.
fn run_at(secs: i64, signal_dbm: Option<i32>, tick: impl Fn(i64) -> Tick) -> Outcome {
    run_with(secs, signal_dbm, |_| false, tick)
}

/// As [`run_at`]; our own speed test runs in the ticks where `speedtest` is true.
fn run_with(secs: i64, signal_dbm: Option<i32>, speedtest: impl Fn(i64) -> bool, tick: impl Fn(i64) -> Tick) -> Outcome {
    let own = |i| Own { speedtest: speedtest(i), ..Own::default() };
    let (o, episodes) = run_full(secs, Setup { signal_dbm, ..WIFI }, own, |i| Some(tick(i)));
    assert_eq!(episodes, 1, "one episode expected");
    o
}

/// The path of a run: its role, the signal of a Wi-Fi station record every 10 s, and the
/// debounce in ticks (live classifier and analyzer).
#[derive(Clone, Copy)]
struct Setup {
    role: IfaceRole,
    signal_dbm: Option<i32>,
    debounce_ticks: u32,
}

const WIFI: Setup = Setup { role: IfaceRole::Wifi, signal_dbm: None, debounce_ticks: 3 };

/// Our own activity in one tick.
#[derive(Clone, Copy, Default)]
struct Own {
    speedtest: bool,
    scan: bool,
    /// The host was late in the tick (`Sample::overrun`).
    late: bool,
}

/// Runs `secs` one-second ticks of one path through the live classifier and the analyzer. The
/// outcome has the live verdict at the last bad tick and the analyzer's last episode; the
/// second value is the number of episodes. A tick of `None` has no link and no address.
fn run_full(secs: i64, setup: Setup, own: impl Fn(i64) -> Own, tick: impl Fn(i64) -> Option<Tick>) -> (Outcome, usize) {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let cfg = crate::model::Classify { debounce_ticks: setup.debounce_ticks, ..Default::default() };
    let mut c = PathClassifier::new(cfg, t0);
    let mut a = Analyzer::new(Opts { debounce_ticks: setup.debounce_ticks, ..Opts::default() });
    let (mut hop_seen, mut live, mut gateway) = (false, Verdict::Unknown, GatewayEvidence::NONE);
    for i in 0..secs {
        let at = t0 + Duration::seconds(i);
        let t = tick(i);
        let mut s = sample(t.unwrap_or(Tick { gw: false, isp: false, net: false }));
        if t.is_none() {
            let link = s.link.take().expect("a read link");
            s.link = Some(LinkState { carrier: false, ipv4: None, gateway: None, ..link });
            (s.gw, s.isp) = (None, None);
        }
        (s.t, s.role, s.speedtest_active, s.scan_active, s.overrun) = (Some(at), setup.role, own(i).speedtest, own(i).scan, own(i).late);
        hop_seen |= s.isp.as_ref().is_some_and(|p| p.ok);
        s.state = c.feed(&s, hop_seen, at).0;
        let v = verdict_of(&[VerdictPath { role: setup.role, state: c.state(), gateway: c.gateway_evidence(), blind: false }], hop_seen);
        if is_bad(s.state) {
            (live, gateway) = (v, c.gateway_evidence());
        }
        a.push(&env(at, Record::Sample(s)));
        if setup.signal_dbm.is_some() && i % 10 == 0 {
            let signal_dbm = setup.signal_dbm;
            let w = WifiStation { iface: "wlo1".into(), connected: true, freq_mhz: Some(5180), signal_dbm, ..Default::default() };
            a.push(&env(at, Record::Wifi(w)));
        }
    }
    let r = a.finish(&[]);
    let e = r.episodes.last().expect("an episode");
    let blinded = e.finding.blinded.iter().map(|b| b.element).collect();
    (Outcome { live, gateway, state: e.state, cause: e.cause, attribution: e.finding.attribution, blinded }, r.episodes.len())
}

/// The outage ticks 100..400 of a 500 s run; `bad` says what answered in them.
fn outage(bad: impl Fn(i64) -> Tick) -> impl Fn(i64) -> Tick {
    move |i| if (100..400).contains(&i) { bad(i) } else { FINE }
}

#[test]
fn a_clean_episode_names_the_layer_live_and_offline() {
    // The gateway answers every tick; the known ISP hop and the internet stop for 300 s.
    let o = run(500, outage(|_| Tick { gw: true, isp: false, net: false }));
    assert_eq!((o.state, o.cause, o.live), (PathState::IspDown, Verdict::LineProblem, Verdict::LineProblem));
    // The hop answers, the internet does not.
    let o = run(500, outage(|_| Tick { gw: true, isp: true, net: false }));
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::InternetProblem, Verdict::InternetProblem));
}

#[test]
fn a_gateway_that_never_answers_proves_no_layer() {
    // The router ignores ICMP for the whole run; the hop answered before the outage.
    let o = run(500, |i| Tick { gw: false, ..outage(|_| Tick { gw: false, isp: false, net: false })(i) });
    assert_eq!(o.state, PathState::IspDown, "a silent gateway is no lan_down");
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

/// ADR 0027: the ISP hop is beyond the router, so its answer proves that the router forwards. Before
/// task 0770 this one path was `single_path`.
#[test]
fn an_answer_of_the_isp_hop_proves_that_a_silent_router_forwards() {
    // The router never answers ping; the hop answers in the outage, the internet does not.
    let o = run(500, |i| Tick { gw: false, ..outage(|_| Tick { gw: false, isp: true, net: false })(i) });
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::InternetProblem, Verdict::InternetProblem));
    // The hop answers in 3 of 4 ticks: under the share of the proof.
    let o = run(500, |i| Tick { gw: false, ..outage(|i| Tick { gw: false, isp: i % 4 != 0, net: false })(i) });
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

#[test]
fn a_run_that_starts_inside_an_outage_proves_no_layer() {
    // The router comes back from a reboot: silent for 30 s, then it answers while its WAN
    // reconnects for 90 s more. The hop was never seen.
    let o = run(300, |i| match i {
        0..30 => Tick { gw: false, isp: false, net: false },
        30..120 => Tick { gw: true, isp: false, net: false },
        _ => FINE,
    });
    assert_eq!(o.state, PathState::WanDown);
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

#[test]
fn a_mixed_episode_proves_no_layer() {
    // 20 % of the bad ticks cannot reach the router, 80 % reach it but not the internet.
    let o = run(500, outage(mixed));
    assert_eq!(o.state, PathState::WanDown, "20 % lan_down is below the near-state share");
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

/// The tick of a mixed outage: 20 % of the bad ticks cannot reach the router, 80 % reach it
/// but not the internet.
fn mixed(i: i64) -> Tick {
    if i < 160 { Tick { gw: false, isp: false, net: false } } else { Tick { gw: true, isp: true, net: false } }
}

#[test]
fn a_weak_radio_blinds_only_the_episode_that_proves_no_layer() {
    // The task 0300 reject row: 80 % wan_down + 20 % lan_down at -78 dBm on one path. On the
    // base it gave a line verdict; it must give single_path and keep the radio blind.
    let o = run_at(500, Some(-78), outage(mixed));
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::SinglePath, Verdict::SinglePath));
    assert!(o.blinded.contains(&Element::Router) && o.blinded.contains(&Element::Line), "{:?}", o.blinded);
    assert_eq!(o.attribution, Attribution::Inconclusive);
    // A clean episode at the same signal: the router answered in every bad tick, so the radio
    // carried them. The layer stands and nothing is blinded (task 0284).
    let o = run_at(500, Some(-78), outage(|_| Tick { gw: true, isp: true, net: false }));
    assert_eq!((o.cause, o.live), (Verdict::InternetProblem, Verdict::InternetProblem));
    assert!(o.blinded.is_empty(), "{:?}", o.blinded);
    assert_eq!(o.attribution, Attribution::Network);
}

/// A path that cannot reach the router (gateway silent), and one that reaches it but not the
/// internet.
pub(super) const LAN_DOWN: Tick = Tick { gw: false, isp: false, net: false };
pub(super) const WAN_DOWN: Tick = Tick { gw: true, isp: true, net: false };

#[test]
fn an_outage_ends_live_as_it_ends_offline_after_the_merge_gap() {
    // Review 0300 R1 (c): 20 s that cannot reach the router, 4 fine ticks, 80 s beyond the router.
    // The analyzer merges a pause up to `merge_gap_s` (5 s) into one episode: 80 of 100 bad ticks
    // with a router answer prove no layer. The live verdict must not start a new outage at the
    // debounced recovery and blame the internet with 80 of 80.
    let o = run(300, |i| match i {
        100..120 => LAN_DOWN,
        124..204 => WAN_DOWN,
        _ => FINE,
    });
    assert_eq!(o.state, PathState::WanDown);
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
    // Review 0300 R1 (a): a recovery of 3 ticks is inside the gap, so live and analyzer read the
    // same 106 bad ticks: 103 with a router answer prove the internet layer in both.
    let o = run(300, |i| match i {
        100..200 | 206..209 => WAN_DOWN,
        203..206 => LAN_DOWN,
        _ => FINE,
    });
    assert_eq!((o.cause, o.live), (Verdict::InternetProblem, Verdict::InternetProblem));
    // A pause longer than the gap starts a new outage, live as offline: the second outage alone
    // decides (a fine tick after the gap ends the outage, review 0316 R2-3).
    let (o, episodes) = run_full(
        180,
        WIFI,
        |_| Own::default(),
        |i| {
            Some(match i {
                10..30 => LAN_DOWN,
                100..180 => WAN_DOWN,
                _ => FINE,
            })
        },
    );
    assert_eq!(episodes, 2);
    assert_eq!((o.cause, o.live), (Verdict::InternetProblem, Verdict::InternetProblem));
    let g = o.gateway;
    assert_eq!((g.bad_ticks, g.answered, g.min_ticks), (80, 80, 3), "the new outage keeps the debounce");
}

#[test]
fn our_own_speed_test_gives_no_gateway_evidence_live_or_offline() {
    // Review 0300 R1 (b): 100 ticks beyond the router during our own speed test, then 3 that
    // cannot reach the router and 3 beyond it. Only the 6 ticks without the test are evidence:
    // 3 of 6 answered, so no layer is proven, live or offline.
    let o = run_with(
        300,
        None,
        |i| (100..200).contains(&i),
        |i| match i {
            100..200 | 203..206 => WAN_DOWN,
            200..203 => LAN_DOWN,
            _ => FINE,
        },
    );
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

#[test]
fn late_ticks_give_no_gateway_evidence_live_or_offline() {
    // Task 0340: as our own speed test, a late tick (`overrun`) is no evidence: its probes beyond
    // the router can have timed out on the stalled host. 100 late ticks beyond the router, then
    // 3 on time that cannot reach the router and 3 beyond it: 3 of 6 answered, no layer, live or
    // offline. Before, the 100 late ticks proved a layer beyond the router.
    let late = |i| Own { late: (100..200).contains(&i), ..Own::default() };
    let (o, episodes) = run_full(300, WIFI, late, |i| {
        Some(match i {
            100..200 | 203..206 => WAN_DOWN,
            200..203 => LAN_DOWN,
            _ => FINE,
        })
    });
    assert_eq!(episodes, 1);
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
    assert_eq!((o.gateway.bad_ticks, o.gateway.answered), (6, 3), "the live evidence counts the ticks on time only");
}

#[test]
fn ticks_without_link_are_no_outage_live_or_offline() {
    // Task 0318 (architecture review of 0300): wired only. 100 s beyond the router, 30 s without
    // link, 2 fine ticks, 100 s beyond the router. The ticks without link are no outage, so the
    // second outage stands alone with 100 of 100 answered, live as offline. Before, live counted
    // them as bad ticks without an answer and kept one outage: 200 of 230, no layer.
    let wired = Setup { role: IfaceRole::Ethernet, ..WIFI };
    let (o, episodes) = run_full(
        400,
        wired,
        |_| Own::default(),
        |i| match i {
            50..150 | 182..282 => Some(WAN_DOWN),
            150..180 => None,
            _ => Some(FINE),
        },
    );
    assert_eq!(episodes, 2, "the ticks without link split the outage");
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::InternetProblem, Verdict::InternetProblem));
}

#[test]
fn too_few_ticks_besides_our_own_activity_prove_no_layer() {
    // Task 0316 (second-family review of 0300, round 2): one Wi-Fi path at -78 dBm. Our 45 s
    // speed test: 10 ticks cannot reach the router, 35 reach it; then 1 tick beyond the router
    // that is not ours. The test explains only 30 s of the 46 s episode, so the episode is
    // network-caused, but one answered tick is no proof: no layer, and the weak radio stays blind.
    let o = run_with(
        300,
        Some(-78),
        |i| (100..145).contains(&i),
        |i| match i {
            100..110 => LAN_DOWN,
            110..146 => WAN_DOWN,
            _ => FINE,
        },
    );
    assert_eq!((o.state, o.cause), (PathState::WanDown, Verdict::SinglePath));
    // Live, the state does not move during our test, and one tick is below the debounce.
    assert_eq!(o.live, Verdict::AllOk);
    assert!(o.blinded.contains(&Element::Router) && o.blinded.contains(&Element::Line), "{:?}", o.blinded);
    // Two ticks are still too few.
    let o = run_with(
        300,
        Some(-78),
        |i| (100..145).contains(&i),
        |i| match i {
            100..110 => LAN_DOWN,
            110..147 => WAN_DOWN,
            _ => FINE,
        },
    );
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::SinglePath, Verdict::AllOk));
    // Our 12 s scan and its 3 s tail beyond the router, then 1 tick beyond it that is not ours.
    let weak = Setup { signal_dbm: Some(-78), ..WIFI };
    let scan = |i| Own { scan: (100..112).contains(&i), ..Own::default() };
    let (o, episodes) = run_full(300, weak, scan, |i| Some(if (100..116).contains(&i) { WAN_DOWN } else { FINE }));
    assert_eq!(episodes, 1);
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::SinglePath, Verdict::AllOk));
    assert!(o.blinded.contains(&Element::Router), "{:?}", o.blinded);
}

#[test]
fn an_episode_that_starts_in_our_scan_names_its_state_offline_from_all_its_ticks() {
    // Round-2 nit of 0300, decided in ADR 0010 rule 1: our 5 s scan and its 3 s tail cannot
    // reach the router, then 22 ticks beyond it, all answered. Live, our ticks never move the
    // state, and 22 of 22 prove the internet layer. Offline the episode is named from all its
    // ticks: 8 of 30 near the router are above the near-state share, so it is `lan_down`. Our
    // own ticks named that state, so it names no layer: offline only fails closed here.
    let scan = |i| Own { scan: (100..105).contains(&i), ..Own::default() };
    let (o, episodes) = run_full(300, WIFI, scan, |i| {
        Some(match i {
            100..108 => LAN_DOWN,
            108..130 => WAN_DOWN,
            _ => FINE,
        })
    });
    assert_eq!(episodes, 1);
    assert_eq!((o.state, o.cause, o.live), (PathState::LanDown, Verdict::SinglePath, Verdict::InternetProblem));
}

#[test]
fn our_own_ticks_never_change_the_layer_offline() {
    // Review 0316 F1: our 5 s scan and its 3 s tail stop at the ISP hop, then 22 ticks beyond
    // it, all answered. Our 8 ticks make the episode `isp_down` offline (8 of 30 are above the
    // near-state share). A line verdict from our own scan would blame the provider's line; the
    // state that our ticks named proves no layer. Live, our ticks never move the state.
    // Review 0340 r1 (Opus f2, Gemini f3): 8 late ticks (`overrun`) at the ISP hop are the same:
    // they name the state but prove no layer. Before, offline gave `LineProblem`.
    let scan = |i: i64| Own { scan: (100..105).contains(&i), ..Own::default() };
    let late = |i: i64| Own { late: (100..108).contains(&i), ..Own::default() };
    for (name, own) in [("our scan", &scan as &dyn Fn(i64) -> Own), ("late ticks", &late)] {
        let (o, _) = run_full(300, WIFI, own, |i| {
            Some(match i {
                100..108 => Tick { gw: true, isp: false, net: false },
                108..130 => WAN_DOWN,
                _ => FINE,
            })
        });
        assert_eq!((o.state, o.cause, o.live), (PathState::IspDown, Verdict::SinglePath, Verdict::InternetProblem), "{name}");
    }
}

#[test]
fn a_longer_debounce_needs_more_evidence_live_and_offline() {
    // Review 0316 F2: a debounce of 6 ticks (for example the `detailed` profile, 500 ms). Our
    // 45 s speed test, then 3 answered ticks beyond the router that are not ours. Live never
    // records the outage (3 < 6), so the report must not prove a layer from 3 ticks either.
    let slow = Setup { signal_dbm: Some(-78), debounce_ticks: 6, ..WIFI };
    let speed = |i| Own { speedtest: (100..145).contains(&i), ..Own::default() };
    let (o, _) = run_full(300, slow, speed, |i| Some(if (100..148).contains(&i) { WAN_DOWN } else { FINE }));
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::AllOk));
    assert!(o.blinded.contains(&Element::Router), "{:?}", o.blinded);
    // With 6 such ticks both sides prove the internet layer.
    let (o, _) = run_full(300, slow, speed, |i| Some(if (100..151).contains(&i) { WAN_DOWN } else { FINE }));
    assert_eq!((o.cause, o.live), (Verdict::InternetProblem, Verdict::InternetProblem));
}

#[test]
fn a_wifi_before_its_first_link_is_no_outage_live_or_offline() {
    // Review 0316 F5: the Wi-Fi has no link for the first 10 s of the run, then it associates
    // into 20 s beyond the router, all answered. The ticks before the first link are no outage
    // on either side: 20 of 20 prove the internet layer live as offline.
    let (o, episodes) = run_full(
        300,
        WIFI,
        |_| Own::default(),
        |i| match i {
            0..10 => None,
            10..30 => Some(WAN_DOWN),
            _ => Some(FINE),
        },
    );
    assert_eq!(episodes, 1);
    assert_eq!((o.state, o.cause, o.live), (PathState::WanDown, Verdict::InternetProblem, Verdict::InternetProblem));
}

#[test]
fn our_own_ticks_never_move_the_live_state() {
    // Review 0316 R2-1 (a): 3 ticks beyond the router prove the internet layer live; then our
    // 5 s scan stops at the ISP hop. Our ticks must not turn the live verdict into the line.
    let scan = |i| Own { scan: (103..108).contains(&i), ..Own::default() };
    let (o, _) = run_full(300, WIFI, scan, |i| {
        Some(match i {
            100..103 => WAN_DOWN,
            103..108 => Tick { gw: true, isp: false, net: false },
            _ => FINE,
        })
    });
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::InternetProblem));
    // (b): 2 ticks beyond the router, our 45 s speed test, 1 tick beyond the router. The 3 ticks
    // are no debounce across our test, so live records no outage.
    let speed = |i| Own { speedtest: (102..147).contains(&i), ..Own::default() };
    let (o, _) = run_full(300, WIFI, speed, |i| {
        Some(match i {
            100..102 | 147 => WAN_DOWN,
            102..147 => LAN_DOWN,
            _ => FINE,
        })
    });
    assert_eq!((o.state, o.cause, o.live), (PathState::LanDown, Verdict::SinglePath, Verdict::AllOk));
}

#[test]
fn a_new_outage_after_the_gap_keeps_the_debounce_live() {
    // Review 0316 R2-2: a debounce of 10 ticks. 10 ticks beyond the router, 7 fine ticks (more
    // than the merge gap, less than the debounce, so live still shows the outage), then 3 ticks
    // beyond the router: a new outage with 3 ticks, below the debounce, live as offline.
    let slow = Setup { debounce_ticks: 10, ..WIFI };
    let (o, episodes) = run_full(
        300,
        slow,
        |_| Own::default(),
        |i| match i {
            100..110 | 117..120 => Some(WAN_DOWN),
            _ => Some(FINE),
        },
    );
    assert_eq!(episodes, 2);
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

#[test]
fn a_clock_step_back_finds_no_old_evidence_live() {
    // Review 0316 R2-3: 300 s beyond the router, 20 fine ticks, then the clock steps back 60 s.
    // 10 ticks that cannot reach the router and 3 beyond it are a new outage: 3 of 13 prove no
    // layer. Before, live kept the old 100 of 100 (no bad tick after the gap had reset it) and
    // the step back looked like no gap: 303 of 313, the internet layer.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut c = PathClassifier::new(crate::model::Classify::default(), t0);
    let ticks = (0..400)
        .map(|i| (i, if (100..400).contains(&i) { WAN_DOWN } else { FINE }))
        .chain((400..420).map(|i| (i, FINE)))
        .chain((360..370).map(|i| (i, LAN_DOWN)))
        .chain((370..373).map(|i| (i, WAN_DOWN)));
    for (i, tick) in ticks {
        let at = t0 + Duration::seconds(i);
        let mut s = sample(tick);
        s.t = Some(at);
        c.feed(&s, true, at);
    }
    let v = verdict_of(&[VerdictPath { role: IfaceRole::Wifi, state: c.state(), gateway: c.gateway_evidence(), blind: false }], true);
    assert_eq!(v, Verdict::SinglePath);
}

#[test]
fn the_report_takes_the_debounce_of_the_session_settings() {
    // Task 0353 (follow-up of 0316): `Opts::for_session` reads the debounce of `meta.config`.
    // 5 answered ticks beyond the router prove the internet layer at the default debounce (3
    // ticks), not at a session debounce of 6.
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let cause = |config: serde_json::Value| {
        let meta = SessionMeta {
            v: 1,
            session: "s".into(),
            started: t0,
            host: "h".into(),
            version: "0".into(),
            point: None,
            label: None,
            note: None,
            config,
            host_id: None,
            tz_offset_s: None,
            clock_synced: None,
            network: None,
            targets: Vec::new(),
            signals: None,
            adapters: Vec::new(),
        };
        let mut a = Analyzer::new(Opts::for_session(Some(&meta)));
        for i in 0..200 {
            let bad = (100..105).contains(&i);
            let mut s = sample(if bad { WAN_DOWN } else { FINE });
            s.state = if bad { PathState::WanDown } else { PathState::Ok };
            a.push(&env(t0 + Duration::seconds(i), Record::Sample(s)));
        }
        a.finish(&[]).episodes.iter().map(|e| e.cause).collect::<Vec<_>>()
    };
    assert_eq!(cause(serde_json::json!({})), [Verdict::InternetProblem]);
    assert_eq!(cause(serde_json::json!({"classify": {"debounce_s": 6.0}})), [Verdict::SinglePath]);
}

//! One Wi-Fi path (task 0300, ADR 0010): the live verdict and the analyzer name a layer only with
//! the gateway evidence of the episode, by one rule. The same samples go through the live path
//! classifier (states and live verdict) and through the analyzer (episode cause). With a weak
//! radio, the episode that proves its layer is not blinded; the one that does not stays blinded.

use super::*;
use crate::analyze::attribution::{Attribution, Element};
use crate::classify::{PathClassifier, VerdictPath, verdict_of};
use crate::model::WifiStation;
use std::net::Ipv4Addr;

/// What answered in one tick of `wlo1`.
#[derive(Clone, Copy)]
struct Tick {
    gw: bool,
    isp: bool,
    net: bool,
}

const FINE: Tick = Tick { gw: true, isp: true, net: true };

fn sample(t: Tick) -> Sample {
    let link = LinkState {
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
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        link,
        gw: Some(probe(t.gw, 4.0)),
        isp: Some(probe(t.isp, 9.0)),
        net: MultiResult { ok: if t.net { 3 } else { 0 }, of: 3, rtt_ms: t.net.then_some(15.0) },
        tcp: None,
        dns: None,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    }
}

/// What a run of `secs` ticks gives: the live verdict at the last bad tick and the analyzer's
/// one episode (its state, cause, attribution and blinded elements).
struct Outcome {
    live: Verdict,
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
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut c = PathClassifier::new(crate::model::Classify::default(), t0);
    let mut a = Analyzer::new(Opts::default());
    let (mut hop_seen, mut live) = (false, Verdict::Unknown);
    for i in 0..secs {
        let at = t0 + Duration::seconds(i);
        let mut s = sample(tick(i));
        s.t = Some(at);
        s.speedtest_active = speedtest(i);
        hop_seen |= s.isp.as_ref().is_some_and(|p| p.ok);
        s.state = c.feed(&s, hop_seen, at).0;
        let v = verdict_of(&[VerdictPath { role: IfaceRole::Wifi, state: c.state(), gateway: c.gateway_evidence() }], hop_seen);
        if is_bad(s.state) {
            live = v;
        }
        a.push(&env(at, Record::Sample(s)));
        if signal_dbm.is_some() && i % 10 == 0 {
            let w = WifiStation { iface: "wlo1".into(), connected: true, freq_mhz: Some(5180), signal_dbm, ..Default::default() };
            a.push(&env(at, Record::Wifi(w)));
        }
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    let e = &r.episodes[0];
    let blinded = e.finding.blinded.iter().map(|b| b.element).collect();
    Outcome { live, state: e.state, cause: e.cause, attribution: e.finding.attribution, blinded }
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
const LAN_DOWN: Tick = Tick { gw: false, isp: false, net: false };
const WAN_DOWN: Tick = Tick { gw: true, isp: true, net: false };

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
    // A pause longer than the gap starts a new outage live: the second outage alone decides.
    // (The analyzer sees two episodes here; the harness reads one, so check the live part only.)
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut c = PathClassifier::new(crate::model::Classify::default(), t0);
    for i in 0..200 {
        let tick = match i {
            10..30 => LAN_DOWN,
            100..180 => WAN_DOWN,
            _ => FINE,
        };
        let mut s = sample(tick);
        s.t = Some(t0 + Duration::seconds(i));
        c.feed(&s, true, t0 + Duration::seconds(i));
    }
    assert_eq!(c.gateway_evidence(), crate::classify::GatewayEvidence { bad_ticks: 80, answered: 80 });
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
    assert_eq!(o.live, Verdict::SinglePath);
    assert!(!matches!(o.cause, Verdict::InternetProblem | Verdict::LineProblem), "{:?}", o.cause);
}

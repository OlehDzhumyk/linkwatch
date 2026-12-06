//! One Wi-Fi path (task 0300, ADR 0010): the live verdict and the analyzer name a layer only with
//! the gateway evidence of the episode, by one rule. The same samples go through the live path
//! classifier (states and live verdict) and through the analyzer (episode cause).

use super::*;
use crate::classify::{PathClassifier, VerdictPath, verdict_of};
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
/// one episode (its state and cause).
struct Outcome {
    live: Verdict,
    state: PathState,
    cause: Verdict,
}

/// Runs `secs` one-second ticks of `wlo1` through the live classifier and the analyzer.
fn run(secs: i64, tick: impl Fn(i64) -> Tick) -> Outcome {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut c = PathClassifier::new(crate::model::Classify::default(), t0);
    let mut a = Analyzer::new(Opts::default());
    let (mut hop_seen, mut live) = (false, Verdict::Unknown);
    for i in 0..secs {
        let at = t0 + Duration::seconds(i);
        let mut s = sample(tick(i));
        s.t = Some(at);
        hop_seen |= s.isp.as_ref().is_some_and(|p| p.ok);
        s.state = c.feed(&s, hop_seen, at).0;
        let v = verdict_of(&[VerdictPath { role: IfaceRole::Wifi, state: c.state(), gateway: c.gateway_evidence() }], hop_seen);
        if is_bad(s.state) {
            live = v;
        }
        a.push(&env(at, Record::Sample(s)));
    }
    let r = a.finish(&[]);
    assert_eq!(r.episodes.len(), 1, "{:#?}", r.episodes);
    Outcome { live, state: r.episodes[0].state, cause: r.episodes[0].cause }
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
    let o =
        run(500, outage(|i| if i < 160 { Tick { gw: false, isp: false, net: false } } else { Tick { gw: true, isp: true, net: false } }));
    assert_eq!(o.state, PathState::WanDown, "20 % lan_down is below the near-state share");
    assert_eq!((o.cause, o.live), (Verdict::SinglePath, Verdict::SinglePath));
}

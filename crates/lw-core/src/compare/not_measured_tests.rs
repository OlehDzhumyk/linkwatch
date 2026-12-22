//! Task 0622, from the ticks to the comparison: the analyzer finds the times in which point `b` had no
//! measurement, and `compare` does not take them as proof. Synthetic data only.
use super::*;
use crate::analyze::{Analyzer, Opts};
use crate::model::{Envelope, LinkState, MultiResult, ProbeResult, Record, Sample};

/// What one path did in one tick.
#[derive(Clone, Copy, PartialEq)]
enum Tick {
    Good,
    NoSample,
    NoResult,
    NoLink,
}

fn sample(role: IfaceRole, sec: i64, tick: Tick) -> Envelope {
    let state = match tick {
        Tick::Good | Tick::NoSample => PathState::Ok,
        Tick::NoResult => PathState::Unknown,
        Tick::NoLink => PathState::LinkDown,
    };
    let s = Sample {
        iface: if role == IfaceRole::Wifi { "wlo1".into() } else { "eth0".into() },
        role,
        link: Some(LinkState { carrier: tick != Tick::NoLink, ..Default::default() }),
        gw: Some(ProbeResult::ok(2.0)),
        net: MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0), host_ms: None },
        state,
        t: Some(t(sec)),
        v6: Default::default(),
        isp: None,
        tcp: None,
        dns: None,
        rx_delta: Some(0),
        tx_delta: Some(0),
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: None,
    };
    Envelope { v: 1, run: "r".into(), seq: 0, ts: t(sec), mono_ns: 0, rec: Record::Sample(s) }
}

/// Point `b` with 20 minutes of ticks: what its Wi-Fi and its cable (when it has one) did at a second.
fn measured(wifi: impl Fn(i64) -> Tick, cable: Option<&dyn Fn(i64) -> Tick>) -> SessionResult {
    let mut analyzer = Analyzer::new(Opts::default());
    for sec in 0..1200 {
        let paths = [Some((IfaceRole::Wifi, wifi(sec))), cable.map(|did| (IfaceRole::Ethernet, did(sec)))];
        for (role, tick) in paths.into_iter().flatten().filter(|(_, tick)| *tick != Tick::NoSample) {
            analyzer.push(&sample(role, sec, tick));
        }
    }
    let mut b = point("b", TrustLevel::Clean, &[]);
    b.report = analyzer.report(&[]);
    b
}

/// The one point `b` with a Wi-Fi tick at each of these seconds.
fn measured_at(seconds: impl Iterator<Item = i64>, tick_s: f64) -> SessionResult {
    let mut analyzer = Analyzer::new(Opts { tick_s, ..Opts::default() });
    seconds.for_each(|sec| analyzer.push(&sample(IfaceRole::Wifi, sec, Tick::Good)));
    let mut b = point("b", TrustLevel::Clean, &[]);
    b.report = analyzer.report(&[]);
    b
}

/// Review 0622 r1 f1 and f3, from the ticks. The kind for an outage of `a`, or of `a` and `c`.
#[test]
fn a_clock_step_and_slow_ticks_of_b_do_not_change_what_it_proved() {
    use CorrelatedKind::{LocalOnly, PartialOverlap, SharedOutage};
    // The clock of `b` was 1 hour ahead for 5 s, then it was right.
    let step = || measured_at((3600..3605).chain(5..7200), 1.0);
    let slow = || measured_at((0..1200).step_by(5), 5.0);
    let rows = [
        ("a step back to before the first tick", step(), (1800, 1820), Some(LocalOnly), PartialOverlap),
        ("no tick in the outage", slow(), (601, 604), None, SharedOutage),
        ("4 ticks in the outage", slow(), (600, 620), Some(LocalOnly), PartialOverlap),
    ];
    for (case, b, outage, alone, two) in rows {
        let failed = |label| point(label, TrustLevel::Clean, &[outage]);
        let kinds = |points| -> Vec<_> { compare(points, &CompareOpts::default()).correlated.into_iter().map(|c| c.kind).collect() };
        let got = (kinds(vec![failed("a"), b.clone()]), kinds(vec![failed("a"), b, failed("c")]));
        assert_eq!(got, (Vec::from_iter(alone), vec![two]), "{case}");
    }
}

#[test]
fn what_the_analyzer_did_not_measure_is_no_proof_in_the_comparison() {
    use Tick::{Good, NoLink, NoResult, NoSample};
    let during = |tick| move |sec: i64| if (600..610).contains(&sec) { tick } else { Good };
    let good = |_: i64| Good;
    let rows: [(&str, SessionResult, bool); 7] = [
        ("the Wi-Fi up", measured(good, None), true),
        ("the Wi-Fi and the cable up", measured(good, Some(&good)), true),
        ("a hole of 10 s", measured(during(NoSample), None), false),
        ("10 ticks without a result", measured(during(NoResult), None), false),
        ("a cable without a link beside active Wi-Fi", measured(good, Some(&during(NoLink))), false),
        ("a hole of 10 s of the cable only", measured(good, Some(&during(NoSample))), false),
        ("a cable that never had a link", measured(good, Some(&|_| NoLink)), true),
    ];
    let mut wrong = Vec::new();
    for (case, b, up) in rows {
        assert_eq!(b.report.episodes.len(), 0, "{case}: b has no outage");
        let rep = compare(vec![point("a", TrustLevel::Clean, &[(600, 610)]), b], &CompareOpts::default());
        let got: Vec<_> = rep.correlated.iter().map(|c| (&c.kind, &c.unaffected[..])).collect();
        let local = [(&CorrelatedKind::LocalOnly, &["b".to_string()][..])];
        if got != if up { &local[..] } else { &[] } {
            wrong.push(format!("{case}: got {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

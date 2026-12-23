//! Two paths (task 0770): a layer beyond the router needs the proof that the router answered, by
//! the rule of one path (ADR 0010). Each row goes through the live path classifiers and the live
//! headline, and through the analyzer and the headline of the report.

use super::one_path_evidence::{FINE, LAN_DOWN, Tick, WAN_DOWN, sample};
use super::*;
use crate::classify::{PathClassifier, VerdictPath, one_path, verdict_of};
use crate::model::LiveVerdict;

const PATHS: [(&str, IfaceRole); 2] = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
const T0: i64 = 1_800_000_000;
/// The seconds of a run.
const SECS: i64 = 400;

/// The router does not answer ping, all beyond it works.
const FINE_NO_PING: Tick = Tick { gw: false, isp: true, net: true };
/// The router answers, the ISP hop and the internet do not.
const LINE_DOWN: Tick = Tick { gw: true, isp: false, net: false };

/// One sequence of the state table.
struct Case {
    name: &'static str,
    /// The tick of a path (0: Wi-Fi, 1: cable) at a second; `None`: no link.
    tick: fn(usize, i64) -> Option<Tick>,
    /// Our own speed test and scan at a second.
    own: fn(i64) -> (bool, bool),
    /// The monitor starts again here: a new run id, new classifiers, the ISP hop not known.
    restart: Option<i64>,
    /// The live headline code at the last bad tick.
    live: &'static str,
    /// The cause and the confidence of each network-caused episode, Wi-Fi and cable by time.
    offline: &'static [(&'static str, attribution::Confidence)],
    /// The code of the report headline.
    report: &'static str,
}

/// What a case gives.
struct Outcome {
    live: crate::verdict::Headline,
    offline: Vec<(&'static str, attribution::Confidence)>,
    report: crate::verdict::Headline,
}

fn run(case: &Case) -> Outcome {
    let at = |i: i64| DateTime::from_timestamp(T0 + i, 0).unwrap();
    let new = |i| PATHS.map(|_| PathClassifier::new(crate::model::Classify::default(), at(i)));
    let (mut live_paths, mut hop_seen, mut live) = (new(0), false, None);
    let mut a = Analyzer::new(Opts::default());
    for i in 0..SECS {
        if case.restart == Some(i) {
            (live_paths, hop_seen) = (new(i), false);
        }
        let mut samples = Vec::new();
        for (p, (iface, role)) in PATHS.iter().enumerate() {
            let t = (case.tick)(p, i);
            let mut s = sample(t.unwrap_or(LAN_DOWN));
            if t.is_none() {
                let link = s.link.take().expect("a read link");
                s.link = Some(LinkState { carrier: false, ipv4: None, gateway: None, ..link });
                (s.gw, s.isp) = (None, None);
            }
            (s.t, s.iface, s.role) = (Some(at(i)), (*iface).into(), *role);
            (s.speedtest_active, s.scan_active) = (case.own)(i);
            hop_seen |= s.isp.as_ref().is_some_and(|h| h.ok);
            samples.push(s);
        }
        let mut states = Vec::new();
        let mut bad = false;
        for (s, c) in samples.iter_mut().zip(live_paths.iter_mut()) {
            s.state = c.feed(s, hop_seen, at(i)).0;
            // A cable without link from the start takes no part (`takes_part_in_verdict`).
            let linked = s.link.as_ref().is_some_and(|l| l.carrier);
            bad |= linked && is_bad(s.state);
            if linked {
                states.push(VerdictPath { role: s.role, state: c.state(), gateway: c.gateway_evidence(), blind: false });
            }
        }
        if bad {
            live = Some(LiveVerdict::new(verdict_of(&states, hop_seen), one_path(&states)));
        }
        for s in samples {
            let mut e = env(at(i), Record::Sample(s));
            if case.restart.is_some_and(|r| i >= r) {
                e.run = "r2".into();
            }
            a.push(&e);
        }
    }
    let r = a.finish(&[]);
    let offline = r.episodes.iter().filter(|e| e.is_network_caused()).map(|e| (e.cause.as_str(), e.finding.confidence)).collect();
    let live = crate::verdict::live_only::headline(live.expect("a bad tick")).expect("a live headline");
    Outcome { live, offline, report: crate::verdict::headline(&r, None) }
}

const NO_OWN: fn(i64) -> (bool, bool) = |_| (false, false);
/// The code of "the router or something behind it".
const UNPROVEN: &str = "router_or_beyond";

/// The ticks of the outage, for a run that starts well.
fn outage(i: i64) -> bool {
    (100..300).contains(&i)
}

#[test]
fn state_table_today() {
    use attribution::Confidence::High;
    let c = |name, tick, own, restart| Case { name, tick, own, restart, live: "", offline: &[("", High)], report: "" };
    let speed: fn(i64) -> (bool, bool) = |i| (outage(i), false);
    let part: fn(i64) -> (bool, bool) = |i| ((150..200).contains(&i), false);
    let scan: fn(i64) -> (bool, bool) = |i| (false, (150..153).contains(&i));
    let rows = [
        c("H1 start inside", |_, i| Some(if i < 200 { LAN_DOWN } else { FINE }), NO_OWN, None),
        c("H2 restart 60 s in", |_, i| Some(if outage(i) { LAN_DOWN } else { FINE }), NO_OWN, Some(160)),
        c("H2b restart, router answers", |_, i| Some(if outage(i) { LINE_DOWN } else { FINE }), NO_OWN, Some(160)),
        c("H3/H4 no ping, all silent", |_, i| Some(if outage(i) { LAN_DOWN } else { FINE_NO_PING }), NO_OWN, None),
        c(
            "H4b no ping, hop answers",
            |_, i| Some(if outage(i) { Tick { net: false, ..FINE_NO_PING } } else { FINE_NO_PING }),
            NO_OWN,
            None,
        ),
        c("H5 wifi proof, cable no ping", |p, i| Some(Tick { gw: p == 0, ..if outage(i) { LAN_DOWN } else { FINE } }), NO_OWN, None),
        c(
            "H5b cable gw lost at start, wifi not",
            |p, i| {
                Some(match (p, i) {
                    (1, 100..160) => LAN_DOWN,
                    _ if outage(i) => LINE_DOWN,
                    _ => FINE,
                })
            },
            NO_OWN,
            None,
        ),
        c(
            "H6 both proof, other lost replies",
            |p, i| {
                Some(match (p, i) {
                    _ if !outage(i) => FINE,
                    (0, 120..123) | (1, 220..223) => LAN_DOWN,
                    _ => LINE_DOWN,
                })
            },
            NO_OWN,
            None,
        ),
        c(
            "H6b half and half",
            |p, i| {
                Some(match (p, i) {
                    _ if !outage(i) => FINE,
                    (0, ..200) | (1, 200..) => LINE_DOWN,
                    _ => LAN_DOWN,
                })
            },
            NO_OWN,
            None,
        ),
        c(
            "H7 20 % lan_down, then line",
            |_, i| {
                Some(match i {
                    100..140 => LAN_DOWN,
                    _ if outage(i) => LINE_DOWN,
                    _ => FINE,
                })
            },
            NO_OWN,
            None,
        ),
        c("H8 speed test all the outage", |_, i| Some(if outage(i) { LINE_DOWN } else { FINE }), speed, None),
        c("H8b speed test in a part", |_, i| Some(if outage(i) { LINE_DOWN } else { FINE }), part, None),
        c("H8c scan in a part", |_, i| Some(if outage(i) { LINE_DOWN } else { FINE }), scan, None),
        c("H9 cable without link", |p, i| (p == 0).then_some(if outage(i) { LINE_DOWN } else { FINE }), NO_OWN, None),
        c("H9b cable without link, silent", |p, i| (p == 0).then_some(if i < 200 { LAN_DOWN } else { FINE }), NO_OWN, None),
        c("H10 answer, then silence", |_, i| Some(if outage(i) { LAN_DOWN } else { FINE }), NO_OWN, None),
        c("control line", |_, i| Some(if outage(i) { LINE_DOWN } else { FINE }), NO_OWN, None),
        c("control internet", |_, i| Some(if outage(i) { WAN_DOWN } else { FINE }), NO_OWN, None),
        c("2 answered ticks", |_, i| Some(if (100..102).contains(&i) { LINE_DOWN } else { FINE }), NO_OWN, None),
    ];
    for row in rows {
        let o = run(&row);
        println!("| {} | {} | {:?} | {} |", row.name, o.live.code, o.offline, o.report.code);
    }
    let _ = UNPROVEN;
    panic!("table");
}

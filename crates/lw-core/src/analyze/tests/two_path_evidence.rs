//! Two paths (task 0770): a layer beyond the router needs the proof that the router answered, by
//! the rule of one path (ADR 0010). Each row goes through the live path classifiers and the live
//! headline, and through the analyzer and the headline of the report.

use super::one_path_evidence::{FINE, LAN_DOWN, Tick, WAN_DOWN, sample};
use super::*;
use crate::analyze::attribution::Confidence::{self, High, Low, Medium};
use crate::classify::{PathClassifier, VerdictPath, one_path, part_proven, share_tick, verdict_of};
use crate::model::LiveVerdict;
use crate::verdict::{Headline, headline, live_only};

/// The paths of a run; a case takes the first [`Case::paths`] of them.
const PATHS: [(&str, IfaceRole); 4] =
    [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet), ("wlo2", IfaceRole::Wifi), ("eth1", IfaceRole::Ethernet)];
const T0: i64 = 1_800_000_000;
/// The seconds of a run.
const SECS: i64 = 400;

/// The router does not answer ping, all beyond it works.
pub(super) const FINE_NO_PING: Tick = Tick { gw: false, isp: true, net: true };
/// The router answers, the ISP hop and the internet do not.
pub(super) const LINE_DOWN: Tick = Tick { gw: true, isp: false, net: false };

/// One sequence of the state table, with the correct result.
pub(super) struct Case {
    pub(super) name: &'static str,
    /// The tick of a path (0: Wi-Fi, 1: cable) at a second; `None`: no link.
    pub(super) tick: fn(usize, i64) -> Option<Tick>,
    /// The paths of the run: the first ones of [`PATHS`].
    pub(super) paths: usize,
    /// The last octet of the gateway address of a path.
    pub(super) gateway: fn(usize) -> u8,
    /// Our own speed test runs on a path at a second.
    pub(super) speed: fn(usize, i64) -> bool,
    /// The sample of a path has no result of the ISP hop at a second: the probe failed on the host.
    pub(super) no_hop: fn(usize, i64) -> bool,
    /// The DNS queries of a path fail at a second.
    pub(super) no_dns: fn(usize, i64) -> bool,
    /// The monitor starts again here: a new run id, new classifiers, the ISP hop not known.
    pub(super) restart: Option<i64>,
    /// The second at which the live headline is read; `None`: the last bad tick.
    pub(super) live_at: Option<i64>,
    /// The code of the live headline at [`Case::live_at`].
    pub(super) live: &'static str,
    /// The cause and the confidence of every network-caused episode of the report.
    pub(super) offline: (&'static str, Confidence),
    /// The same for the episodes of the paths after the first one, when they differ.
    pub(super) offline_rest: Option<(&'static str, Confidence)>,
    /// The code of the report headline.
    pub(super) report: &'static str,
}

/// What a case gives.
struct Outcome {
    live: Headline,
    /// The path, the cause and the confidence of each network-caused episode.
    offline: Vec<(String, &'static str, Confidence)>,
    report: Headline,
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
        for (p, (iface, role)) in PATHS.iter().enumerate().take(case.paths) {
            let t = (case.tick)(p, i);
            let mut s = sample(t.unwrap_or(LAN_DOWN));
            if t.is_none() {
                let link = s.link.take().expect("a read link");
                s.link = Some(LinkState { carrier: false, ipv4: None, gateway: None, ..link });
                (s.gw, s.isp) = (None, None);
            }
            s.isp = s.isp.filter(|_| !(case.no_hop)(p, i));
            // DNS is behind the router too: it answers when the internet does, except in `no_dns`.
            let dns = t.is_some_and(|t| t.net) && !(case.no_dns)(p, i);
            s.dns = Some(if dns { ProbeResult::ok(12.0) } else { ProbeResult::fail("timeout") });
            if let Some(l) = s.link.as_mut().filter(|l| l.carrier) {
                l.gateway = Some(std::net::Ipv4Addr::new(192, 0, 2, (case.gateway)(p)));
            }
            (s.t, s.iface, s.role) = (Some(at(i)), (*iface).into(), *role);
            s.speedtest_active = (case.speed)(p, i);
            hop_seen |= s.isp.as_ref().is_some_and(|h| h.ok);
            samples.push(s);
        }
        let mut states = Vec::new();
        let mut bad = false;
        for (p, s) in samples.iter_mut().enumerate() {
            s.state = live_paths[p].feed(s, hop_seen, at(i)).0;
            if let Some(note) = live_paths[p].evidence_mut().tick_note() {
                share_tick(&p, note, [0, 1, 2, 3].iter().zip(live_paths.iter_mut().map(PathClassifier::evidence_mut)));
            }
        }
        for (s, c) in samples.iter().zip(&live_paths) {
            // A cable without link from the start takes no part (`takes_part_in_verdict`).
            let linked = s.link.as_ref().is_some_and(|l| l.carrier);
            bad |= linked && is_bad(s.state);
            if linked {
                states.push(VerdictPath { role: s.role, state: c.state(), gateway: c.gateway_evidence(), blind: false });
            }
        }
        if bad && case.live_at.is_none_or(|t| i <= t) {
            let part_proven = part_proven(&states);
            live = Some(LiveVerdict { part_proven, ..LiveVerdict::new(verdict_of(&states, hop_seen), one_path(&states)) });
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
    let caused = r.episodes.iter().filter(|e| e.is_network_caused());
    let offline = caused.map(|e| (e.iface.clone(), e.cause.as_str(), e.finding.confidence)).collect();
    let live = live_only::headline(live.expect("a bad tick")).expect("a live headline");
    Outcome { live, offline, report: headline(&r, None) }
}

/// Our own speed test runs never, or the ISP hop always has a result.
const NEVER: fn(usize, i64) -> bool = |_, _| false;

/// The seconds of the outage, for a run that starts well.
fn outage(i: i64) -> bool {
    (100..300).contains(&i)
}

/// `bad` in the outage, `good` else.
pub(super) fn in_outage(i: i64, bad: Tick, good: Tick) -> Option<Tick> {
    Some(if outage(i) { bad } else { good })
}

/// The exact sentence of a headline code.
fn sentence(code: &str) -> Option<&'static str> {
    Some(match code {
        "router_or_beyond" => {
            "All paths failed, and no path proves that the router answered through the whole outage — the fault is the router or the connection behind it, and they cannot be told apart."
        }
        "line" => "All paths reached the router but failed at the ISP hop — issue is on the access line.",
        "line_part" => {
            "All paths failed, but not every path proves alone that the router answered through the whole outage. The ISP hop did not answer on the paths that give this result — issue is on the access line."
        }
        "internet_part" => {
            "All paths failed, but not every path proves alone that the router answered through the whole outage. The ISP hop answered on one path at least, and external internet targets timed out."
        }
        "upstream" => {
            "All paths reached the router but failed beyond it — the answers of the ISP hop do not show whether the line or the internet failed."
        }
        "upstream_part" => {
            "All paths failed, but not every path proves alone that the router answered through the whole outage. The paths that give this result failed beyond the router, and the answers of the ISP hop do not show whether the line or the internet failed."
        }
        "single_upstream" => {
            "The one path reached the router but failed beyond it. The answers of the provider's first hop do not show whether the line or the internet failed. With one path, the router itself is not excluded."
        }
        "internet" => "Local network and ISP hop answered, but external internet targets timed out.",
        "router" => "All monitored paths failed at the router — router rebooted, stalled, or LAN stopped responding.",
        _ => return None,
    })
}

/// Runs the rows and names every one with a wrong result.
pub(super) fn check(rows: &[Case]) {
    let mut wrong = Vec::new();
    for c in rows {
        let o = run(c);
        let got = (o.live.code, o.report.code);
        let wrong_episode = |(iface, cause, conf): &(String, &'static str, Confidence)| {
            let want = c.offline_rest.filter(|_| iface != PATHS[0].0).unwrap_or(c.offline);
            (*cause, *conf) != want
        };
        if got != (c.live, c.report) || o.offline.is_empty() || o.offline.iter().any(wrong_episode) {
            wrong.push(format!("{}: live {}, report {}, episodes {:?}", c.name, got.0, got.1, o.offline));
        }
        for h in [o.live, o.report] {
            if let Some(want) = sentence(h.code).filter(|t| *t != h.text) {
                wrong.push(format!("{}: {:?}, want {want:?}", c.name, h.text));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// No path has the proof: the router and the connection behind it are not separated.
pub(super) const OPEN: Case = Case {
    name: "",
    tick: |_, _| None,
    paths: 2,
    gateway: |_| 1,
    speed: NEVER,
    no_hop: NEVER,
    no_dns: NEVER,
    restart: None,
    live_at: None,
    live: "router_or_beyond",
    offline: ("router_or_beyond", Medium),
    offline_rest: None,
    report: "router_or_beyond",
};

#[test]
fn fs_a19_a_run_that_starts_in_a_router_outage_names_no_layer_beyond_the_router() {
    check(&[
        Case { name: "H1 the session starts in the outage", tick: |_, i| Some(if i < 200 { LAN_DOWN } else { FINE }), ..OPEN },
        // The new run keeps no answer of the run before. The report has the ticks of both runs in
        // one episode: its first 60 s are `lan_down` with a router that answered before.
        Case {
            name: "H2 a restart 60 s into the outage",
            tick: |_, i| in_outage(i, LAN_DOWN, FINE),
            restart: Some(160),
            offline: ("router_problem", High),
            report: "router",
            ..OPEN
        },
    ]);
}

#[test]
fn fs_a20_a_router_that_never_answers_ping_is_not_told_from_the_line() {
    // A dead router and a dead line give the same ticks: H3 and H4 are one row.
    check(&[Case { name: "H3, H4 all silent", tick: |_, i| in_outage(i, LAN_DOWN, FINE_NO_PING), ..OPEN }]);
}

#[test]
fn router_answers_in_a_part_of_the_ticks_or_under_our_own_load_are_no_proof() {
    check(&[
        Case {
            name: "H7 20 % cannot reach the router, then the line",
            tick: |_, i| in_outage(i, if i < 140 { LAN_DOWN } else { LINE_DOWN }, FINE),
            ..OPEN
        },
        // Live, our own ticks never move the state.
        Case {
            name: "H8 our speed test runs in the whole outage",
            tick: |_, i| in_outage(i, LINE_DOWN, FINE),
            speed: |_, i| outage(i),
            live: "all_ok_clean",
            ..OPEN
        },
    ]);
}

/// The differences between live and offline that ADR 0027 names: live has the ticks of this run and the
/// state of now, the report has the whole episode.
#[test]
fn live_and_offline_differ_only_as_adr_0027_says() {
    check(&[
        // Our own ticks never move the live state; offline they change the state of the episode.
        Case {
            name: "60 s without internet, then the hop fails too under our own speed test",
            tick: |_, i| in_outage(i, if i < 160 { WAN_DOWN } else { LINE_DOWN }, FINE),
            speed: |_, i| (160..300).contains(&i),
            live: "internet",
            ..OPEN
        },
        Case {
            name: "the line fails, the router hangs in the last 8 %",
            tick: |_, i| in_outage(i, if i < 284 { LINE_DOWN } else { LAN_DOWN }, FINE),
            live: "router",
            ..OPEN
        },
        // The new run never saw the ISP hop.
        Case {
            name: "a restart inside a line outage",
            tick: |_, i| in_outage(i, LINE_DOWN, FINE),
            restart: Some(160),
            live: "upstream",
            offline: ("line_problem", High),
            report: "line",
            ..OPEN
        },
        // The report compares the cable with the Wi-Fi only when it fails in half of the outage.
        Case {
            name: "the cable gets link in the last 40 % of the outage, the Wi-Fi loses replies only there",
            tick: |p, i| match p {
                0 => in_outage(i, if i >= 220 && i % 5 == 0 { LAN_DOWN } else { LINE_DOWN }, FINE),
                _ if i < 220 => None,
                _ => loses_replies(1, i + 2),
            },
            live: "line_part",
            offline: ("single_path", Low),
            offline_rest: Some(("line_problem", High)),
            report: "single_incidents",
            ..OPEN
        },
        Case {
            name: "the router is silent on the cable in 30 % of the outage",
            tick: |p, i| in_outage(i, if p == 1 && i % 10 < 3 { LAN_DOWN } else { LINE_DOWN }, FINE),
            live: "line_part",
            offline: ("mixed", High),
            report: "mixed",
            ..OPEN
        },
        Case {
            name: "the line fails for 120 s, then the hop answers and the internet does not",
            tick: |_, i| in_outage(i, if i < 220 { LINE_DOWN } else { WAN_DOWN }, FINE),
            live: "internet",
            offline: ("line_problem", High),
            report: "line",
            ..OPEN
        },
        Case {
            name: "the first answer of the ISP hop comes 120 s after a start in the outage",
            tick: |_, i| {
                Some(if i < 120 {
                    LINE_DOWN
                } else if i < 200 {
                    WAN_DOWN
                } else {
                    FINE
                })
            },
            live: "internet",
            offline: ("upstream_problem", High),
            report: "upstream",
            ..OPEN
        },
        Case {
            name: "the paths have answers in turn, the cable loses its link in the last 5 s",
            tick: |p, i| if p == 1 && i >= 295 { None } else { loses_replies(p, i) },
            live: "single_failing",
            offline: ("line_problem", High),
            report: "line_part",
            ..OPEN
        },
    ]);
}

/// One of ten router replies of path `p` is lost, in other ticks on each path.
fn loses_replies(p: usize, i: i64) -> Option<Tick> {
    in_outage(i, if i % 10 == 5 * p as i64 { LAN_DOWN } else { LINE_DOWN }, FINE)
}

/// The router answered in a part of the outage, under the share of the proof. No sentence says that
/// it did not answer (review r1 f1).
#[test]
fn a_router_that_answered_in_a_part_of_the_outage_is_not_called_silent() {
    check(&[
        Case {
            name: "r1 b: a start in a router hang of 100 s, then the WAN is down for 100 s",
            tick: |_, i| {
                Some(match i {
                    0..100 => LAN_DOWN,
                    100..200 => LINE_DOWN,
                    _ => FINE,
                })
            },
            ..OPEN
        },
        Case {
            name: "r1 c: the Wi-Fi loses 10 % of the router replies, the cable none",
            tick: |p, i| if p == 0 { loses_replies(p, i) } else { in_outage(i, LINE_DOWN, FINE) },
            live: "line_part",
            offline: ("line_problem", High),
            report: "line_part",
            ..OPEN
        },
    ]);
}

/// The router answered, on one path at least: the layer, the attribution and the confidence stay.
#[test]
fn a_router_answer_on_one_path_keeps_the_layer_of_two_paths() {
    const LINE: Case = Case {
        name: "",
        tick: |_, i| in_outage(i, LINE_DOWN, FINE),
        paths: 2,
        gateway: |_| 1,
        speed: NEVER,
        no_hop: NEVER,
        no_dns: NEVER,
        restart: None,
        live_at: None,
        live: "line",
        offline: ("line_problem", High),
        offline_rest: None,
        report: "line",
    };
    const INTERNET: Case = Case { live: "internet", offline: ("internet_problem", High), report: "internet", ..LINE };
    check(&[
        Case { name: "control: the line", ..LINE },
        Case { name: "control: the internet", tick: |_, i| in_outage(i, WAN_DOWN, FINE), ..INTERNET },
        Case {
            name: "H4b a router that never answers ping, the ISP hop answers in the outage",
            tick: |_, i| in_outage(i, Tick { net: false, ..FINE_NO_PING }, FINE_NO_PING),
            ..INTERNET
        },
        Case {
            name: "H5 the router answers on the Wi-Fi, never on the cable",
            tick: |p, i| in_outage(i, LINE_DOWN, FINE).map(|t| Tick { gw: p == 0, ..t }),
            live: "line_part",
            report: "line_part",
            ..LINE
        },
        // The cable never reaches the router: its silent ISP hop is no fact of the line.
        Case {
            name: "H5 the ISP hop answers on the Wi-Fi, nothing answers on the cable",
            tick: |p, i| in_outage(i, WAN_DOWN, FINE).map(|t| if p == 0 { t } else { Tick { gw: false, isp: t.isp && !outage(i), ..t } }),
            live: "internet_part",
            report: "internet_part",
            ..INTERNET
        },
        Case {
            name: "H6 both have the proof, other lost replies on each",
            tick: |p, i| {
                let lost = if p == 0 { 120..123 } else { 220..223 };
                in_outage(i, if lost.contains(&i) { LAN_DOWN } else { LINE_DOWN }, FINE)
            },
            ..LINE
        },
        Case { name: "H8b our speed test runs in a part of the outage", speed: |_, i| (150..200).contains(&i), ..LINE },
        Case {
            name: "H10 answers, then silence in the same run",
            tick: |_, i| in_outage(i, LAN_DOWN, FINE),
            live: "router",
            offline: ("router_problem", High),
            report: "router",
            ..LINE
        },
        // One path alone: the answer of ADR 0010, as before.
        Case {
            name: "H9 a cable without link beside one Wi-Fi",
            tick: |p, i| in_outage(i, LINE_DOWN, FINE).filter(|_| p == 0),
            live: "single_line",
            offline: ("line_problem", Low),
            report: "single_line",
            ..LINE
        },
        // Live, 2 ticks are below the debounce.
        Case {
            name: "a drop of 2 ticks, the router answers in both",
            tick: |_, i| Some(if (100..102).contains(&i) { LINE_DOWN } else { FINE }),
            live: "all_ok_clean",
            ..LINE
        },
    ]);
}

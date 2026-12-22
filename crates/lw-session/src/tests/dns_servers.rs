//! Task 0311 (1.0 A10): two DNS servers in rotation, all paths ask the same one in the same tick
//! (task 0303). A server that the paths did not need never blames the network: one dead server
//! among working ones keeps the verdict `AllOk`, with no episode. Both servers dead is a real DNS
//! outage. Task 0370: the report names a server that failed every query while another answered.

use super::hop::{sample, session};
use super::*;
use crate::analyze::reclassify::Reclassifier;
use crate::model::{PathState, ProbeResult, Record, Sample, Verdict};
use std::net::Ipv4Addr;

/// A DNS query every this many ticks; the servers take turns, one per query.
const DNS_EVERY: i64 = 5;
/// The first two take turns; the third is the one server of a changed list.
const SERVERS: [Ipv4Addr; 3] = [Ipv4Addr::new(192, 0, 2, 53), Ipv4Addr::new(198, 51, 100, 53), Ipv4Addr::new(203, 0, 113, 53)];

/// The server whose turn it is at `sec`.
fn turn(sec: i64) -> usize {
    (sec / DNS_EVERY) as usize % 2
}

/// The query of a path at a query tick `sec`: the server and whether it answered; `None`: no query.
type Query = fn(i64, &str) -> Option<(usize, bool)>;

/// Changes one sample, after its query is set.
type Tune = fn(&mut Sample, i64);

/// A 10-minute session on two paths. The states are those of the classifier, as recorded live.
fn dns_session(query: Query, tune: Tune) -> tempfile::TempDir {
    let mut samples = Vec::new();
    let mut mono = 0u64;
    let mut cls = Reclassifier::for_session(None);
    for sec in 0..600 {
        for iface in ["eth0", "wlo1"] {
            let mut env = sample(iface, sec, mono, true, true, PathState::Unknown);
            if let Record::Sample(s) = &mut env.rec {
                if sec % DNS_EVERY == 0
                    && let Some((i, ok)) = query(sec, iface)
                {
                    let d = if ok { ProbeResult::ok(8.0) } else { ProbeResult::fail("timeout") };
                    s.dns = Some(d.from_server(SERVERS[i]));
                }
                tune(s, sec);
            }
            cls.apply(&mut env);
            samples.push(env);
            mono += 1;
        }
    }
    session(&samples, &[])
}

struct Case {
    name: &'static str,
    query: Query,
    tune: Tune,
    /// The server that the report names, and the number of its queries.
    named: Option<(usize, &'static str)>,
    verdict: Verdict,
    episodes: &'static [PathState],
}

/// A healthy session in which the report names `named`.
fn healthy(name: &'static str, query: Query, named: Option<(usize, &'static str)>) -> Case {
    Case { name, query, tune: |_, _| {}, named, verdict: Verdict::AllOk, episodes: &[] }
}

/// A real DNS outage on both paths: no server is named.
fn outage(name: &'static str, query: Query) -> Case {
    Case { verdict: Verdict::Dns, episodes: &[PathState::DnsDown, PathState::DnsDown], ..healthy(name, query, None) }
}

/// The ISP hop and the internet do not answer from second 400: a line outage on the path.
fn line_out(s: &mut Sample, sec: i64) {
    if sec >= 400 {
        (s.isp, s.net.ok, s.net.rtt_ms) = (Some(ProbeResult::fail("timeout")), 0, None);
    }
}

/// The rows with a line outage: the paths do not reach the internet, so a lost query says nothing
/// about its server (review 0370 r1 f1).
fn line_outage(name: &'static str, query: Query, named: Option<(usize, &'static str)>) -> Case {
    let episodes = &[PathState::IspDown, PathState::IspDown];
    Case { tune: line_out, verdict: Verdict::LineProblem, episodes, ..healthy(name, query, named) }
}

/// Server 1 fails every query that it gets, and gets queries only before second 50: 5 per path.
fn five_queries_per_path(sec: i64) -> Option<(usize, bool)> {
    let i = turn(sec);
    (i == 0 || sec < 50).then_some((i, i == 0))
}

fn cases() -> Vec<Case> {
    vec![
        healthy("one of two servers dead all session", |s, _| Some((turn(s), turn(s) != 1)), Some((1, "120"))),
        healthy("answers for 400 s, then fails every query for 200 s", |s, _| Some((turn(s), turn(s) != 0 || s < 400)), None),
        healthy("one of two servers dead for part of the session", |s, _| Some((turn(s), turn(s) != 0 || !(200..400).contains(&s))), None),
        healthy("control: no server dead", |s, _| Some((turn(s), true)), None),
        outage("control: both servers dead for 200 s", |s, _| Some((turn(s), !(200..400).contains(&s)))),
        outage("the only configured server is dead", |_, _| Some((0, false))),
        line_outage(
            "the list changes to one server as the line fails",
            |s, _| {
                if s < 400 { Some((turn(s), true)) } else { Some((2, false)) }
            },
            None,
        ),
        // 80 queries before the outage; the 80 lost ones in it do not count.
        line_outage("dead server, then a line outage", |s, _| Some((turn(s), turn(s) != 1 && s < 400)), Some((1, "80"))),
        // The paths reach the internet in a DNS outage, so its lost queries count: 120, not 80.
        Case {
            named: Some((1, "120")),
            ..outage("dead server, then both servers dead for 200 s", |s, _| Some((turn(s), turn(s) != 1 && !(200..400).contains(&s))))
        },
        healthy("10 failed queries, 5 on each of two paths", |s, _| five_queries_per_path(s), Some((1, "10"))),
        healthy("9 failed queries", |s, iface| five_queries_per_path(s).filter(|_| iface == "eth0" || s != 45), None),
        // A lost query during our own speed test says nothing, as in the classifier.
        Case {
            tune: |s, sec| s.speedtest_active = sec % DNS_EVERY == 0 && turn(sec) == 1,
            ..healthy("lost only during our own speed test", |s, _| Some((turn(s), turn(s) != 1)), None)
        },
        // A query from a path without link says nothing about the server: 60 queries, not 120.
        Case {
            tune: |s, _| {
                if s.iface == "wlo1" {
                    let l = s.link.as_mut().expect("a read link");
                    (l.carrier, l.up, l.ipv4, l.gateway) = (false, false, None, None);
                    (s.gw, s.isp, s.net.ok, s.net.rtt_ms) = (None, None, 0, None);
                }
            },
            ..healthy("dead server, one path never linked", |s, iface| Some((turn(s), iface == "eth0" && turn(s) != 1)), Some((1, "60")))
        },
        // Nobody read the link of wlo1 and its internet probes fail (task 0628): its lost queries say
        // nothing about the server either.
        Case {
            tune: |s, _| {
                if s.iface == "wlo1" {
                    (s.link, s.isp, s.net.ok, s.net.rtt_ms) = (None, None, 0, None);
                }
            },
            ..healthy("dead server, one path blind", |s, iface| Some((turn(s), iface == "eth0" && turn(s) != 1)), Some((1, "60")))
        },
    ]
}

#[test]
fn a_dead_dns_server_among_working_ones_is_named_and_never_blames_the_network() {
    // Every row is checked; the failures are listed together.
    let mut fails = Vec::new();
    for c in cases() {
        let d = dns_session(c.query, c.tune);
        for reclassify in [false, true] {
            let r = load(d.path(), &LoadOpts { reclassify, ..Default::default() }).unwrap();
            let what = format!("{} (reclassify {reclassify})", c.name);
            let eps: Vec<PathState> = r.report.episodes.iter().map(|e| e.state).collect();
            assert_eq!(eps, c.episodes, "{what}: {:?}", r.report.episodes);
            assert_eq!((r.report.network_incidents > 0), !c.episodes.is_empty(), "{what}");
            assert!(r.report.security_events.is_empty(), "{what}: {:?}", r.report.security_events);
            let h = crate::verdict::headline(&r.report, None);
            assert_eq!(h.verdict, Some(c.verdict), "{what}: {}", h.text);
            let named: Vec<(String, String)> = r
                .report
                .findings_msg
                .iter()
                .filter(|m| m.code == "f_dns_server_dead")
                .map(|m| (m.args["server"].clone(), m.args["n"].clone()))
                .collect();
            let want: Vec<(String, String)> = c.named.iter().map(|(i, n)| (SERVERS[*i].to_string(), n.to_string())).collect();
            if named != want {
                fails.push(format!("{what}: named {named:?}, want {want:?}"));
            }
            // The counts are no part of the report format.
            assert!(serde_json::to_value(&r.report).unwrap().get("dns_servers").is_none(), "{what}");
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

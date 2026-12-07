//! Task 0311 (1.0 A10): two DNS servers in rotation, all paths ask the same one in the same tick
//! (task 0303). A server that the paths did not need never blames the network: one dead server
//! among working ones keeps the verdict `AllOk`, with no episode. Both servers dead is a real DNS
//! outage. The report does not name the dead server yet: the case is on the "cannot see" list
//! (task 0313).

use super::hop::{sample, session};
use super::*;
use crate::analyze::reclassify::Reclassifier;
use crate::model::{PathState, ProbeResult, Record, Verdict};
use std::net::Ipv4Addr;

/// A DNS query every this many ticks; the servers take turns, one per query.
const DNS_EVERY: i64 = 5;
const SERVERS: [Ipv4Addr; 2] = [Ipv4Addr::new(192, 0, 2, 53), Ipv4Addr::new(198, 51, 100, 53)];

/// A 10-minute session on two paths. `dead(server, sec)`: the server does not answer at `sec`.
/// The states are those of the classifier, as recorded live.
fn dns_session(dead: impl Fn(usize, i64) -> bool) -> tempfile::TempDir {
    let mut samples = Vec::new();
    let mut mono = 0u64;
    let mut cls = Reclassifier::for_session(None);
    for sec in 0..600 {
        for iface in ["eth0", "wlo1"] {
            let mut env = sample(iface, sec, mono, true, true, PathState::Unknown);
            if let Record::Sample(s) = &mut env.rec
                && sec % DNS_EVERY == 0
            {
                let i = (sec / DNS_EVERY) as usize % SERVERS.len();
                let mut d = if dead(i, sec) { ProbeResult::fail("timeout") } else { ProbeResult::ok(8.0) };
                d.server = Some(SERVERS[i]);
                s.dns = Some(d);
            }
            cls.apply(&mut env);
            samples.push(env);
            mono += 1;
        }
    }
    session(&samples, &[])
}

#[test]
fn a_dead_dns_server_among_working_ones_never_blames_the_network() {
    // Name, the dead server at a second, the headline verdict, the episode states.
    type Row = (&'static str, fn(usize, i64) -> bool, Verdict, &'static [PathState]);
    let rows: [Row; 4] = [
        ("one of two servers dead all session", |i, _| i == 1, Verdict::AllOk, &[]),
        ("one of two servers dead for part of the session", |i, s| i == 0 && (200..400).contains(&s), Verdict::AllOk, &[]),
        ("control: no server dead", |_, _| false, Verdict::AllOk, &[]),
        // Both dead for 200 s: a real DNS outage on both paths.
        ("control: both servers dead for 200 s", |_, s| (200..400).contains(&s), Verdict::Dns, &[PathState::DnsDown, PathState::DnsDown]),
    ];
    for (name, dead, want, want_eps) in rows {
        let d = dns_session(dead);
        for reclassify in [false, true] {
            let r = load(d.path(), &LoadOpts { reclassify, ..Default::default() }).unwrap();
            let what = format!("{name} (reclassify {reclassify})");
            let eps: Vec<PathState> = r.report.episodes.iter().map(|e| e.state).collect();
            assert_eq!(eps, want_eps, "{what}: {:?}", r.report.episodes);
            assert_eq!((r.report.network_incidents > 0), !want_eps.is_empty(), "{what}");
            let h = crate::verdict::headline(&r.report, None);
            assert_eq!(h.verdict, Some(want), "{what}: {}", h.text);
        }
    }
}

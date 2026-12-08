//! Task 0224 end to end: recorded samples with DNS server classes, path states from the real
//! classifier (`Reclassifier`, as `--reclassify` and the live loop), give the DNS cause of the
//! incident (scenarios 1, 2 and 4 of the task, every class failing, and a lease that names only
//! the gateway).

use super::*;
use crate::analyze::attribution::NetworkCause;
use crate::analyze::reclassify::Reclassifier;
use crate::model::{ClassTally, Classify, DnsAnswer, DnsClass};
use std::net::Ipv4Addr;

/// The answer of each class during the outage; `None`: the class is not in the resolver set.
#[derive(Clone, Copy)]
struct Outage {
    router: Option<DnsAnswer>,
    provider: Option<DnsAnswer>,
    public: Option<DnsAnswer>,
    /// The internet answers ICMP and TCP: the outage is DNS only.
    internet: bool,
}

const DNS_EVERY: i64 = 10;
/// Two router rounds with three classes: the router is asked at 30 and 60, and answers at 90.
const OUTAGE: std::ops::Range<i64> = 30..90;

impl Outage {
    fn classes(self) -> Vec<(DnsClass, DnsAnswer)> {
        [(DnsClass::Router, self.router), (DnsClass::Provider, self.provider), (DnsClass::Public, self.public)]
            .into_iter()
            .filter_map(|(c, a)| a.map(|a| (c, a)))
            .collect()
    }
}

/// One sample of a path at tick `i`: a DNS query every `DNS_EVERY` ticks, the classes in turn.
/// The state is left `Unknown`: the classifier sets it.
fn sample_at(iface: &str, role: IfaceRole, i: i64, o: Outage) -> Record {
    let out = OUTAGE.contains(&i);
    let classes = o.classes();
    let k = i64::try_from(classes.len()).unwrap();
    let (class, outage_answer) = classes[usize::try_from((i / DNS_EVERY) % k).unwrap()];
    let answer = if out { outage_answer } else { DnsAnswer::Ok };
    let asked = i % DNS_EVERY == 0;
    let dns = asked.then(|| if answer.is_answer() { ProbeResult::ok(12.0) } else { ProbeResult::fail("dns_servfail") });
    let net_ok = if out && !o.internet { 0 } else { 3 };
    Record::Sample(Sample {
        iface: iface.into(),
        role,
        link: LinkState {
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(Ipv4Addr::new(192, 0, 2, 10)),
            gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
            ..LinkState::default()
        },
        gw: Some(ProbeResult::ok(2.0)),
        isp: Some(ProbeResult::ok(8.0)),
        net: MultiResult { ok: net_ok, of: 3, rtt_ms: Some(15.0) },
        tcp: Some(MultiResult { ok: if net_ok > 0 { 2 } else { 0 }, of: 2, rtt_ms: Some(20.0) }),
        dns_class: asked.then_some(class),
        dns_answer: asked.then_some(answer),
        dns_used: asked.then_some(class != DnsClass::Public),
        dns,
        rx_delta: 0,
        tx_delta: 0,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta: None,
    })
}

fn report_of(o: Outage) -> Report {
    let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut a = Analyzer::new(Opts::default());
    let mut states = Reclassifier::new(Classify::default());
    for i in 0..150 {
        let t = t0 + Duration::seconds(i);
        for (iface, role) in [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)] {
            let mut e = env(t, sample_at(iface, role, i, o));
            states.apply(&mut e);
            a.push(&e);
        }
    }
    a.finish(&[])
}

fn dns_cause(e: &Episode) -> Option<NetworkCause> {
    e.finding.dns_cause()
}

#[test]
fn the_dns_cause_names_the_failing_server_class() {
    use DnsAnswer::{Ok, Refused, Servfail, Timeout};
    let all = |a| Outage { router: Some(a), provider: Some(a), public: Some(a), internet: true };
    // (case, outage, layer verdict, DNS cause)
    let rows = [
        (
            "s1 provider outage",
            Outage { router: Some(Servfail), provider: Some(Servfail), public: Some(Ok), internet: true },
            Verdict::Dns,
            Some(NetworkCause::DnsProvider),
        ),
        // Review r1 f2: the first router failure falls in an `ok` tick; it still counts.
        (
            "s2 router relay hangs for two router rounds",
            Outage { router: Some(Timeout), provider: Some(Ok), public: Some(Ok), internet: true },
            Verdict::Dns,
            Some(NetworkCause::DnsRouter),
        ),
        ("every class fails", all(Timeout), Verdict::Dns, Some(NetworkCause::DnsAll)),
        ("s4 the internet fails too", Outage { internet: false, ..all(Timeout) }, Verdict::InternetProblem, None),
        // Review r1 f4: the lease names only the gateway. A SERVFAIL is a reply: the relay works
        // and its upstream (the provider) fails.
        (
            "no provider class, router SERVFAIL",
            Outage { router: Some(Servfail), provider: None, public: Some(Ok), internet: true },
            Verdict::Dns,
            Some(NetworkCause::DnsProvider),
        ),
        (
            "no provider class, router timeout",
            Outage { router: Some(Timeout), provider: None, public: Some(Ok), internet: true },
            Verdict::Dns,
            Some(NetworkCause::DnsRouter),
        ),
        (
            "no provider class, router REFUSED",
            Outage { router: Some(Refused), provider: None, public: Some(Ok), internet: true },
            Verdict::Dns,
            Some(NetworkCause::DnsRouter),
        ),
    ];
    for (name, outage, verdict, cause) in rows {
        let r = report_of(outage);
        assert!(!r.episodes.is_empty(), "{name}");
        for e in &r.episodes {
            assert_eq!(e.cause, verdict, "{name}: {e:#?}");
            assert_eq!(dns_cause(e), cause, "{name}");
        }
    }
}

/// The support pack quotes the counts per class of the incident (scenario 1), with the query
/// that opened the outage.
#[test]
fn the_episode_keeps_the_dns_counts_per_class() {
    let o = Outage { router: Some(DnsAnswer::Servfail), provider: Some(DnsAnswer::Servfail), public: Some(DnsAnswer::Ok), internet: true };
    let r = report_of(o);
    let e = r.episodes.first().unwrap();
    // Queries at 30..90 step 10: router, provider, public, router, provider, public. The router
    // answers at 90; the provider streak holds the episode until the provider answers at 100.
    let counts = e.finding.dns_classes.unwrap();
    assert_eq!(
        (counts.router, counts.provider, counts.public),
        (ClassTally { ok: 1, fail: 2 }, ClassTally { ok: 0, fail: 2 }, ClassTally { ok: 2, fail: 0 })
    );
}

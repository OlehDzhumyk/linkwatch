//! Task 0224 end to end: recorded samples with DNS server classes give the DNS cause of the
//! incident (scenarios 1, 2 and 4 of the task, and every class failing).

use super::*;
use crate::analyze::attribution::NetworkCause;
use crate::model::{ClassTally, DnsAnswer, DnsClass};

/// The answer of each class during the outage.
#[derive(Clone, Copy)]
struct Outage {
    router: DnsAnswer,
    provider: DnsAnswer,
    public: DnsAnswer,
    /// The internet answers ICMP: the outage is DNS only.
    icmp: bool,
}

const DNS_EVERY: i64 = 10;
const OUTAGE: std::ops::Range<i64> = 40..100;

/// One sample of a path at tick `i`. A DNS query every `DNS_EVERY` ticks, the classes in turn.
fn sample_at(iface: &str, role: IfaceRole, i: i64, o: Outage) -> Record {
    let out = OUTAGE.contains(&i);
    let class = DnsClass::ALL[usize::try_from((i / DNS_EVERY) % 3).unwrap()];
    let answer = match class {
        _ if !out => DnsAnswer::Ok,
        DnsClass::Router => o.router,
        DnsClass::Provider => o.provider,
        DnsClass::Public => o.public,
    };
    let dns = (i % DNS_EVERY == 0).then(|| if answer.is_answer() { ProbeResult::ok(12.0) } else { ProbeResult::fail("dns_servfail") });
    let state = match (out, o.icmp) {
        (false, _) => PathState::Ok,
        (true, true) => PathState::DnsDown,
        (true, false) => PathState::WanDown,
    };
    let net_ok = if out && !o.icmp { 0 } else { 3 };
    Record::Sample(Sample {
        iface: iface.into(),
        role,
        link: LinkState { present: true, up: true, carrier: true, ..LinkState::default() },
        gw: Some(ProbeResult::ok(2.0)),
        isp: Some(ProbeResult::ok(8.0)),
        net: MultiResult { ok: net_ok, of: 3, rtt_ms: Some(15.0) },
        tcp: Some(MultiResult { ok: if net_ok > 0 { 2 } else { 0 }, of: 2, rtt_ms: Some(20.0) }),
        dns_class: dns.as_ref().map(|_| class),
        dns_answer: dns.as_ref().map(|_| answer),
        dns,
        rx_delta: 0,
        tx_delta: 0,
        state,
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
    for i in 0..140 {
        let t = t0 + Duration::seconds(i);
        a.push(&env(t, sample_at("wlo1", IfaceRole::Wifi, i, o)));
        a.push(&env(t, sample_at("eth0", IfaceRole::Ethernet, i, o)));
    }
    a.finish(&[])
}

fn dns_cause(e: &Episode) -> Option<NetworkCause> {
    e.finding
        .network_causes
        .iter()
        .copied()
        .find(|c| matches!(c, NetworkCause::DnsRouter | NetworkCause::DnsProvider | NetworkCause::DnsAll))
}

#[test]
fn the_dns_cause_names_the_failing_server_class() {
    use DnsAnswer::{Ok, Servfail, Timeout};
    // (case, outage, layer verdict, DNS cause)
    let rows = [
        (
            "s1 provider outage",
            Outage { router: Servfail, provider: Servfail, public: Ok, icmp: true },
            Verdict::Dns,
            Some(NetworkCause::DnsProvider),
        ),
        (
            "s2 router relay hangs",
            Outage { router: Timeout, provider: Ok, public: Ok, icmp: true },
            Verdict::Dns,
            Some(NetworkCause::DnsRouter),
        ),
        (
            "every class fails",
            Outage { router: Timeout, provider: Timeout, public: Timeout, icmp: true },
            Verdict::Dns,
            Some(NetworkCause::DnsAll),
        ),
        (
            "s4 the internet fails too",
            Outage { router: Timeout, provider: Timeout, public: Timeout, icmp: false },
            Verdict::InternetProblem,
            None,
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

/// The support pack quotes the counts per class of the incident (scenario 1).
#[test]
fn the_episode_keeps_the_dns_counts_per_class() {
    let o = Outage { router: DnsAnswer::Servfail, provider: DnsAnswer::Servfail, public: DnsAnswer::Ok, icmp: true };
    let r = report_of(o);
    let e = r.episodes.first().unwrap();
    // Queries at ticks 40..100 step 10: classes provider, public, router, provider, public, router.
    let counts = e.finding.dns_classes.unwrap();
    assert_eq!(
        (counts.router, counts.provider, counts.public),
        (ClassTally { ok: 0, fail: 2 }, ClassTally { ok: 0, fail: 2 }, ClassTally { ok: 2, fail: 0 })
    );
}

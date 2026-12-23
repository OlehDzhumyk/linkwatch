//! Task 0224: the DNS causes of the counted network incidents, and their counts per class.

use super::*;
use crate::analyze::Episode;
use crate::analyze::attribution::{Finding, NetworkCause};
use crate::model::{ClassTally, DnsClassCounts, IfaceRole, IncidentOrigin, PathState};
use chrono::{DateTime, Duration, Utc};

fn t0() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// A network-caused DNS episode at minute `min` with the DNS cause `cause` and its counts.
fn dns_ep(min: i64, cause: Option<NetworkCause>, counts: Option<DnsClassCounts>) -> Episode {
    let mut finding = Finding::network();
    finding.network_causes = cause.into_iter().collect();
    finding.dns_classes = counts;
    Episode {
        iface: "eth0".into(),
        role: IfaceRole::Ethernet,
        start: t0() + Duration::minutes(min),
        end: t0() + Duration::minutes(min) + Duration::seconds(60),
        duration_s: 60.0,
        ticks: 60,
        state: PathState::DnsDown,
        onset_state: PathState::DnsDown,
        cause: Verdict::Dns,
        origin: IncidentOrigin::Network,
        band: None,
        speedtest_active: false,
        context: vec![],
        context_msg: vec![],
        finding,
        one_path: false,
        part_proven: false,
    }
}

#[test]
fn each_dns_incident_counts_once_by_its_cause_with_the_counts_per_class() {
    let s1 = DnsClassCounts {
        router: ClassTally { ok: 0, fail: 2 },
        provider: ClassTally { ok: 0, fail: 2 },
        public: ClassTally { ok: 2, fail: 0 },
    };
    let s2 = DnsClassCounts {
        router: ClassTally { ok: 0, fail: 3 },
        provider: ClassTally { ok: 1, fail: 0 },
        public: ClassTally { ok: 1, fail: 0 },
    };
    let session = [
        dns_ep(0, Some(NetworkCause::DnsProvider), Some(s1)),
        dns_ep(10, Some(NetworkCause::DnsRouter), Some(s2)),
        dns_ep(20, Some(NetworkCause::DnsAll), None),
        // An old session: a DNS incident without a class.
        dns_ep(30, None, None),
    ];
    let got = DnsCauses::from_episodes([session.as_slice()]);
    assert_eq!((got.router, got.provider, got.all), (1, 1, 1));
    // Review r1 f5: each ask quotes the counts of its own cause only.
    assert_eq!((got.router_classes, got.classes), (s2, s1));
    let times = AskTimes::from_sessions([session.as_slice()], |_, e| e.start);
    let incidents = |ev: Option<&AskEvidence<DateTime<Utc>>>| ev.map_or(0, AskEvidence::incidents);
    assert_eq!((incidents(times.dns_router()), incidents(times.dns())), (1, 3), "the router DNS ask quotes its own incident only");
    assert_eq!(DnsCauses::from_episodes([&session[3..]]), DnsCauses::default(), "an old session: no class, the old ask");
}

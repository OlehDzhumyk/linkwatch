//! The DNS cause that the `dns` headline names (task 0224): which server class failed.

use super::Headline;
use crate::analyze::Report;
use crate::analyze::attribution::NetworkCause;
use crate::model::Verdict;
use std::collections::BTreeMap;

/// The most frequent DNS cause of the network-caused `dns` episodes of `report` (ties: the
/// first of router, provider, all). `None` for a session before task 0224.
pub(super) fn of(report: &Report) -> Option<NetworkCause> {
    let causes = report.episodes.iter().filter(|e| e.cause == Verdict::Dns && e.is_network_caused()).filter_map(|e| e.finding.dns_cause());
    let mut votes = [(NetworkCause::DnsRouter, 0u32), (NetworkCause::DnsProvider, 0), (NetworkCause::DnsAll, 0)];
    for c in causes {
        if let Some(v) = votes.iter_mut().find(|v| v.0 == c) {
            v.1 += 1;
        }
    }
    // `max_by_key` keeps the last maximum: reversed, the first of router, provider, all wins.
    votes.into_iter().rev().filter(|v| v.1 > 0).max_by_key(|v| v.1).map(|v| v.0)
}

/// The `dns` sentence, with the failing server class when the analyzer named it.
pub(super) fn headline(verdict: Option<Verdict>, cause: Option<NetworkCause>) -> Headline {
    let (code, text) = match cause {
        Some(NetworkCause::DnsRouter) => {
            ("dns_router", "IP probes succeeded, but the router's DNS failed while other DNS servers answered — check the router.")
        }
        Some(NetworkCause::DnsProvider) => {
            ("dns_provider", "IP probes succeeded, but the provider's DNS servers failed while public DNS servers answered.")
        }
        Some(NetworkCause::DnsAll) => {
            ("dns_all", "IP probes succeeded, but every DNS server failed — DNS traffic may be blocked on the way.")
        }
        _ => ("dns", "IP probes succeeded, but DNS name resolution failed."),
    };
    Headline { verdict, code, args: BTreeMap::new(), text: text.into() }
}

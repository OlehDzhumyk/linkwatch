//! The DNS cause that the `dns` headline names (task 0224): which server class failed.

use super::Headline;
use crate::analyze::attribution::NetworkCause;
use crate::analyze::{Episode, Report};
use crate::model::{DnsClass, Verdict};
use std::collections::BTreeMap;

/// The DNS cause of the `dns` headline: the analyzer cause, with the router cause split by what
/// the analyzer could compare it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsCause {
    /// The router failed while the provider class answered (or a session without the counts).
    Router,
    /// The router failed and no provider class was asked (the lease names only the gateway): the
    /// relay and the provider DNS behind it cannot be told apart (task 0489, the analyzer line
    /// `a_dns_router_or_upstream`).
    RouterOrUpstream,
    Provider,
    All,
}

impl DnsCause {
    /// The cause of one episode, from its finding.
    fn of(e: &Episode) -> Option<Self> {
        let no_provider = || e.finding.dns_classes.is_some_and(|c| c.of(DnsClass::Provider).is_empty());
        match e.finding.dns_cause()? {
            NetworkCause::DnsRouter if no_provider() => Some(Self::RouterOrUpstream),
            NetworkCause::DnsRouter => Some(Self::Router),
            NetworkCause::DnsProvider => Some(Self::Provider),
            NetworkCause::DnsAll => Some(Self::All),
            _ => None,
        }
    }
}

/// The most frequent DNS cause of the network-caused `dns` episodes of `report` (ties: the
/// first of router, router or upstream, provider, all). `None` for a session before task 0224.
pub(super) fn of(report: &Report) -> Option<DnsCause> {
    let causes = report.episodes.iter().filter(|e| e.cause == Verdict::Dns && e.is_network_caused()).filter_map(DnsCause::of);
    let mut votes = [DnsCause::Router, DnsCause::RouterOrUpstream, DnsCause::Provider, DnsCause::All].map(|c| (c, 0u32));
    for c in causes {
        if let Some(v) = votes.iter_mut().find(|v| v.0 == c) {
            v.1 += 1;
        }
    }
    // `max_by_key` keeps the last maximum: reversed, the first in the list wins.
    votes.into_iter().rev().filter(|v| v.1 > 0).max_by_key(|v| v.1).map(|v| v.0)
}

/// The `dns` sentence, with the failing server class when the analyzer named it.
pub(super) fn headline(verdict: Option<Verdict>, cause: Option<DnsCause>) -> Headline {
    let (code, text) = match cause {
        Some(DnsCause::Router) => {
            ("dns_router", "IP probes succeeded, but the router's DNS failed while other DNS servers answered — check the router.")
        }
        Some(DnsCause::RouterOrUpstream) => (
            "dns_router_or_upstream",
            "IP probes succeeded, but the router's DNS failed while public DNS servers answered — the router or the provider DNS behind it failed.",
        ),
        Some(DnsCause::Provider) => (
            "dns_provider",
            "IP probes succeeded, but the assigned DNS servers (from the DHCP lease) failed while public DNS servers answered.",
        ),
        Some(DnsCause::All) => ("dns_all", "IP probes succeeded, but every DNS server failed — DNS traffic may be blocked on the way."),
        None => ("dns", "IP probes succeeded, but DNS name resolution failed."),
    };
    Headline { verdict, code, args: BTreeMap::new(), text: text.into() }
}

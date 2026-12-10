//! The DNS cause that the `dns` headline names (task 0224): which server class failed.

use super::Headline;
use crate::analyze::attribution::NetworkCause;
use crate::analyze::{Episode, Report};
use crate::model::{DnsClass, Verdict};
use std::collections::BTreeMap;

/// The DNS cause of the `dns` headline: the analyzer cause, with the router and the provider
/// cause split by what the analyzer could compare them with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsCause {
    /// The router failed while the provider class answered (or a session without the counts).
    Router,
    /// The router failed and no provider class answered (no answer from another assigned DNS
    /// server was counted): the relay and the provider DNS behind it cannot be told apart (task
    /// 0489, the analyzer line `a_dns_router_or_upstream`).
    RouterOrUpstream,
    /// The assigned DNS servers (from the DHCP lease) failed.
    Provider,
    /// The router relay answered SERVFAIL and no provider class was asked (`a_dns_provider_relay`):
    /// the provider DNS behind the router failed (review 0489 r1 f3).
    ProviderRelay,
    All,
}

impl DnsCause {
    /// The cause of one episode, from its finding. The one place of the split: the headline vote
    /// and the pack DNS ask (`pack_rules::DnsCauses`) use it. A session before the counts keeps the
    /// precise words (`Router`, `Provider`).
    #[must_use]
    pub fn of_episode(e: &Episode) -> Option<Self> {
        let provider = e.finding.dns_classes.map(|c| c.of(DnsClass::Provider));
        match e.finding.dns_cause()? {
            NetworkCause::DnsRouter if provider.is_some_and(|p| p.ok == 0) => Some(Self::RouterOrUpstream),
            NetworkCause::DnsRouter => Some(Self::Router),
            NetworkCause::DnsProvider if provider.is_some_and(|p| p.is_empty()) => Some(Self::ProviderRelay),
            NetworkCause::DnsProvider => Some(Self::Provider),
            NetworkCause::DnsAll => Some(Self::All),
            _ => None,
        }
    }

    /// The analyzer cause: the side of the vote.
    #[must_use]
    pub const fn side(self) -> NetworkCause {
        match self {
            Self::Router | Self::RouterOrUpstream => NetworkCause::DnsRouter,
            Self::Provider | Self::ProviderRelay => NetworkCause::DnsProvider,
            Self::All => NetworkCause::DnsAll,
        }
    }

    /// The cause of a group of `causes` of one side: the softer words only when every cause of
    /// the group has them (one router vote with a provider class that answered is the router).
    #[must_use]
    pub fn narrow(side: NetworkCause, causes: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut of_side = causes.into_iter().filter(|c| c.side() == side).peekable();
        let first = *of_side.peek()?;
        let precise = match side {
            NetworkCause::DnsRouter => Self::Router,
            NetworkCause::DnsProvider => Self::Provider,
            _ => return Some(first),
        };
        Some(if of_side.any(|c| c == precise) { precise } else { first })
    }
}

/// The DNS cause of the network-caused `dns` episodes of `report`: the most frequent analyzer
/// cause (ties: the first of router, provider, all; review 0489 r1 f1: the router votes are one
/// side), narrowed by [`DnsCause::narrow`]. `None` for a session before task 0224.
pub(super) fn of(report: &Report) -> Option<DnsCause> {
    let causes: Vec<DnsCause> =
        report.episodes.iter().filter(|e| e.cause == Verdict::Dns && e.is_network_caused()).filter_map(DnsCause::of_episode).collect();
    let sides = [NetworkCause::DnsRouter, NetworkCause::DnsProvider, NetworkCause::DnsAll];
    let votes = sides.map(|s| (s, causes.iter().filter(|c| c.side() == s).count()));
    // `max_by_key` keeps the last maximum: reversed, the first in the list wins.
    let side = votes.into_iter().rev().filter(|v| v.1 > 0).max_by_key(|v| v.1)?.0;
    DnsCause::narrow(side, causes)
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
        Some(DnsCause::ProviderRelay) => (
            "dns_provider_relay",
            "IP probes succeeded, but the router's DNS relay answered SERVFAIL while public DNS servers answered — the provider DNS behind the router failed.",
        ),
        Some(DnsCause::All) => ("dns_all", "IP probes succeeded, but every DNS server failed — DNS traffic may be blocked on the way."),
        None => ("dns", "IP probes succeeded, but DNS name resolution failed."),
    };
    Headline { verdict, code, args: BTreeMap::new(), text: text.into() }
}

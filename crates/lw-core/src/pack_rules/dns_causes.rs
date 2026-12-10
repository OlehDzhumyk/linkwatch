//! The DNS causes of the network incidents of a pack, and their queries per server class
//! (task 0224): the reader of the DNS ask (router or provider) and the counts it quotes.

use crate::analyze::attribution::NetworkCause;
use crate::analyze::{Episode, SessionResult, network_incidents};
use crate::model::{DnsClassCounts, Verdict};
use crate::verdict::DnsCause;

/// The `dns` incidents of a pack by their DNS cause. An incident without a DNS cause (a session
/// before task 0224, or classes that name nothing) is in none of the counts: it keeps the old
/// ask to the provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DnsCauses {
    /// Incidents with the cause `dns_router`: the ask goes to the router.
    pub router: u32,
    /// The `router` incidents in which no provider class answered (`DnsCause::RouterOrUpstream`,
    /// review 0489 r1 f4): the router ask names the router or the provider DNS behind it.
    pub router_or_upstream: u32,
    /// Incidents with the cause `dns_provider`.
    pub provider: u32,
    /// Incidents with the cause `dns_all`.
    pub all: u32,
    /// The DNS queries of the `dns_router` incidents, by server class: the router ask quotes them.
    pub router_classes: DnsClassCounts,
    /// The DNS queries of the `dns_provider` and `dns_all` incidents, by server class: the
    /// resolver ask quotes them (review r1 f5).
    pub classes: DnsClassCounts,
}

impl DnsCauses {
    /// From the counted episodes of a pack: the one polluted rule (`counted_episodes`).
    pub fn from_sessions(sessions: &[SessionResult]) -> Self {
        Self::from_episodes(super::counted_episodes(sessions))
    }

    /// `sessions`: the episodes of each session, sorted by start, as the report keeps them.
    pub fn from_episodes<'a>(sessions: impl IntoIterator<Item = &'a [Episode]>) -> Self {
        let mut out = Self::default();
        for (cause, eps) in sessions.into_iter().flat_map(network_incidents) {
            if cause == Verdict::Dns {
                out.add(eps);
            }
        }
        out
    }

    /// One `dns` incident, named by [`incident_cause`].
    fn add(&mut self, eps: &[Episode]) {
        let (n, classes) = match incident_cause(eps) {
            Some(NetworkCause::DnsRouter) => (&mut self.router, &mut self.router_classes),
            Some(NetworkCause::DnsProvider) => (&mut self.provider, &mut self.classes),
            Some(NetworkCause::DnsAll) => (&mut self.all, &mut self.classes),
            _ => return,
        };
        *n += 1;
        let causes = eps.iter().filter_map(DnsCause::of_episode);
        if DnsCause::narrow(NetworkCause::DnsRouter, causes) == Some(DnsCause::RouterOrUpstream) {
            self.router_or_upstream += 1;
        }
        for counts in eps.iter().filter_map(|e| e.finding.dns_classes.as_ref()) {
            classes.merge(counts);
        }
    }

    /// Every router DNS incident has no provider class that answered: the router ask names the
    /// router or the provider DNS behind it, not the relay alone.
    #[must_use]
    pub const fn router_unproven(&self) -> bool {
        self.router > 0 && self.router_or_upstream == self.router
    }

    /// The `dns` incidents of `total` that no DNS cause names (they keep the old ask).
    #[must_use]
    pub fn unnamed(&self, total: u32) -> u32 {
        total.saturating_sub(self.router + self.provider + self.all)
    }
}

/// The DNS cause of a `dns` incident: the first DNS cause of its episodes. The one place of this
/// rule for the pack: the counts here and the times of the asks (`AskTimes`) use it.
pub(super) fn incident_cause(eps: &[Episode]) -> Option<NetworkCause> {
    eps.iter().find_map(|e| e.finding.dns_cause())
}

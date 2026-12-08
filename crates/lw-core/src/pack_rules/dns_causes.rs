//! The DNS causes of the network incidents of a pack, and their queries per server class
//! (task 0224): the reader of the DNS ask (router or provider) and the counts it quotes.

use crate::analyze::attribution::NetworkCause;
use crate::analyze::{Episode, SessionResult, network_incidents};
use crate::model::{DnsClassCounts, Verdict};

/// The `dns` incidents of a pack by their DNS cause. An incident without a DNS cause (a session
/// before task 0224, or classes that name nothing) is in none of the counts: it keeps the old
/// ask to the provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DnsCauses {
    /// Incidents with the cause `dns_router`: the ask goes to the router.
    pub router: u32,
    /// Incidents with the cause `dns_provider`.
    pub provider: u32,
    /// Incidents with the cause `dns_all`.
    pub all: u32,
    /// The DNS queries of the episodes of those incidents, by server class.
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

    /// One `dns` incident: the first DNS cause of its episodes names it.
    fn add(&mut self, eps: &[Episode]) {
        let cause = eps
            .iter()
            .flat_map(|e| &e.finding.network_causes)
            .copied()
            .find(|c| matches!(c, NetworkCause::DnsRouter | NetworkCause::DnsProvider | NetworkCause::DnsAll));
        let n = match cause {
            Some(NetworkCause::DnsRouter) => &mut self.router,
            Some(NetworkCause::DnsProvider) => &mut self.provider,
            Some(NetworkCause::DnsAll) => &mut self.all,
            _ => return,
        };
        *n += 1;
        for counts in eps.iter().filter_map(|e| e.finding.dns_classes.as_ref()) {
            self.classes.merge(counts);
        }
    }

    /// The `dns` incidents of `total` that no DNS cause names (they keep the old ask).
    #[must_use]
    pub fn unnamed(&self, total: u32) -> u32 {
        total.saturating_sub(self.router + self.provider + self.all)
    }
}

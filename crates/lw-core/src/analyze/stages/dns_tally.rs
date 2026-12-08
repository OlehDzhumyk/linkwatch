//! The DNS queries of a `dns_down` episode per server class (task 0224, review r1 f2 and f4).
//!
//! The classifier needs [`crate::classify::limits::DNS_FAILS_TO_COUNT`] failed queries of a class
//! before the path state is `dns_down`, so the first failed queries of an outage fall in ticks that
//! are still good. [`DnsLead`] keeps them, per class, until the class answers; the first bad tick
//! of the episode takes them. So the episode counts the whole streak that opened it, as the
//! classifier saw it.

use crate::classify::internet_down;
use crate::model::{DnsAnswer, DnsClass, DnsClassCounts, Sample};
use attribution::DnsFacts;

use super::super::*;

/// The DNS query of one tick: its server class, whether it got an answer, and whether the server
/// replied SERVFAIL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::analyze) struct DnsQuery {
    pub class: DnsClass,
    pub ok: bool,
    pub servfail: bool,
}

impl DnsQuery {
    /// The classed DNS query of a sample; an unclassed one (old sessions) is none.
    pub(in crate::analyze) fn of(s: &Sample) -> Option<Self> {
        let class = s.dns_class?;
        let ok = s.dns.as_ref()?.ok;
        Some(Self { class, ok, servfail: s.dns_answer == Some(DnsAnswer::Servfail) })
    }
}

/// Adds one query to the facts of an episode.
pub(in crate::analyze) fn add(facts: &mut DnsFacts, q: DnsQuery) {
    facts.classes.add(q.class, q.ok);
    facts.router_servfail += u32::from(q.class == DnsClass::Router && !q.ok && q.servfail);
}

/// The failed queries of each class in good ticks since that class last answered.
#[derive(Debug, Clone, Default)]
pub(in crate::analyze) struct DnsLead {
    fails: DnsFacts,
}

impl DnsLead {
    /// A good tick with link. A query lost in a discounted tick does not count, as in the
    /// classifier (`classify::DnsMemory::record`). An answer clears the streak of its class. A
    /// tick with the internet down clears every streak (review r1 f3).
    pub(in crate::analyze) fn good_tick(&mut self, s: &Sample, discounted: bool) {
        if internet_down(s) {
            *self = Self::default();
            return;
        }
        match DnsQuery::of(s) {
            Some(q) if q.ok => self.clear(q.class),
            Some(q) if !discounted => add(&mut self.fails, q),
            _ => {}
        }
    }

    /// The streaks so far; the lead is empty after it.
    pub(in crate::analyze) fn take(&mut self) -> DnsFacts {
        std::mem::take(&mut self.fails)
    }

    fn clear(&mut self, class: DnsClass) {
        let mut kept = DnsClassCounts::default();
        for c in DnsClass::ALL.into_iter().filter(|c| *c != class) {
            let t = self.fails.classes.of(c);
            for _ in 0..t.fail {
                kept.add(c, false);
            }
        }
        if class == DnsClass::Router {
            self.fails.router_servfail = 0;
        }
        self.fails.classes = kept;
    }
}

/// Adds the lead to the facts of an episode.
pub(in crate::analyze) fn merge(facts: &mut DnsFacts, lead: DnsFacts) {
    facts.classes.merge(&lead.classes);
    facts.router_servfail += lead.router_servfail;
}

//! The DNS queries of a `dns_down` episode per server class (task 0224, review r1 f2 and f4).
//!
//! The classifier needs [`crate::classify::limits::DNS_FAILS_TO_COUNT`] failed queries of a class
//! before the path state is `dns_down`, so the first failed queries of an outage fall in ticks that
//! are still good. [`DnsLead`] keeps them, per class, until the class answers; the first bad tick
//! of the episode takes them. So the episode counts the whole streak that opened it, as the
//! classifier saw it.

use crate::classify::internet_down;
use crate::classify::limits::DNS_FAILS_TO_COUNT;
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

/// The failed queries of each class in good ticks since that class last answered, and the classes
/// that answered at least once in the session.
#[derive(Debug, Clone, Default)]
pub(in crate::analyze) struct DnsLead {
    fails: DnsFacts,
    /// The class answered once (index: [`DnsClass::ALL`]). A class that never answered is unknown,
    /// not failing (review r2 f1): a network that blocks public DNS, a gateway that refuses.
    answered: [bool; 3],
    /// The run of the last tick: a new run starts the classifier again, and the lead too.
    run: String,
}

impl DnsLead {
    /// A tick of `run`. A new run (a restart) clears the streaks, as the classifier of the live
    /// loop starts again (review r2 f2).
    pub(in crate::analyze) fn enter(&mut self, run: &str) {
        if self.run != run {
            self.fails = DnsFacts::default();
            self.run = run.to_string();
        }
    }

    /// A tick without link: the classifier forgets its DNS streaks, so the lead does too.
    pub(in crate::analyze) fn no_link(&mut self) {
        self.fails = DnsFacts::default();
    }

    /// A good tick with link. An answer clears the streak of its class. A failure counts only
    /// outside an open episode (`in_episode`: the episode counts its own bad ticks only), not in a
    /// discounted tick (as `classify::DnsMemory::record`), and at most
    /// [`DNS_FAILS_TO_COUNT`]` - 1` per class: one more failure makes the bad tick. A tick with the
    /// internet down clears every streak (review r1 f3).
    pub(in crate::analyze) fn good_tick(&mut self, s: &Sample, discounted: bool, in_episode: bool) {
        if internet_down(s) {
            self.fails = DnsFacts::default();
            return;
        }
        match DnsQuery::of(s) {
            Some(q) if q.ok => {
                self.note(q);
                self.fails.classes = keep(&self.fails.classes, |c| c != q.class);
                if q.class == DnsClass::Router {
                    self.fails.router_servfail = 0;
                }
            }
            Some(q) if !discounted && !in_episode && self.fails.classes.of(q.class).fail < DNS_FAILS_TO_COUNT - 1 => {
                add(&mut self.fails, q);
            }
            _ => {}
        }
    }

    /// Notes the answer of a query of any tick: its class is known.
    pub(in crate::analyze) fn note(&mut self, q: DnsQuery) {
        if q.ok {
            self.answered[index(q.class)] = true;
        }
    }

    /// The streaks so far; the lead is empty after it.
    pub(in crate::analyze) fn take(&mut self) -> DnsFacts {
        std::mem::take(&mut self.fails)
    }

    /// Removes from `facts` each class that never answered in the session: it is unknown.
    pub(in crate::analyze) fn known_only(&self, facts: &mut DnsFacts) {
        facts.classes = keep(&facts.classes, |c| self.answered[index(c)]);
        if !self.answered[index(DnsClass::Router)] {
            facts.router_servfail = 0;
        }
    }
}

fn index(class: DnsClass) -> usize {
    DnsClass::ALL.iter().position(|c| *c == class).unwrap_or(0)
}

/// The tallies of the classes for which `kept` holds; the others are empty.
fn keep(counts: &DnsClassCounts, kept: impl Fn(DnsClass) -> bool) -> DnsClassCounts {
    let of = |c: DnsClass| if kept(c) { counts.of(c) } else { Default::default() };
    DnsClassCounts { router: of(DnsClass::Router), provider: of(DnsClass::Provider), public: of(DnsClass::Public) }
}

/// Adds the lead to the facts of an episode.
pub(in crate::analyze) fn merge(facts: &mut DnsFacts, lead: DnsFacts) {
    facts.classes.merge(&lead.classes);
    facts.router_servfail += lead.router_servfail;
}

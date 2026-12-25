//! Which echo events of a path are stored (task 0668): one rate bound for each path, so a path that is down does not take the
//! place of another one. What the bound leaves out is counted in the next event of the path.

use super::super::limits::{ECHO_EVENTS, TTL_EQUAL};
use super::Arrived;
use crate::model::{EchoKind, EventKind, LateReply, ReplyTtl};
use chrono::{DateTime, Utc};
use lw_sense::budget::Budget;
use std::collections::BTreeMap;
use std::net::IpAddr;

#[derive(Default)]
pub(super) struct Keeper {
    paths: BTreeMap<String, PathEvents>,
}

struct PathEvents {
    budget: Budget,
    /// The last event that the bound left out, of either kind: there is one as long as the budget has a count that no event
    /// has. It is stored with that count when no other event comes.
    held: Option<Held>,
    /// The TTL of each target.
    ttls: BTreeMap<(EchoKind, u32), TargetTtl>,
}

enum Held {
    Late(LateReply),
    /// With the address of the target.
    Ttl(IpAddr, ReplyTtl),
}

/// The TTL of the answers of one target.
struct TargetTtl {
    from: IpAddr,
    /// The value of the last event.
    stored: Option<u8>,
    /// The answers in sequence with one value, up to now.
    now: Option<Equal>,
    /// The last value that [`TTL_EQUAL`] answers in sequence had, and the tick of the first of them.
    stable: Option<(u8, DateTime<Utc>)>,
}

/// Answers in sequence with the value `ttl`: their count, and the tick of the first one.
#[derive(Clone, Copy)]
struct Equal {
    ttl: u8,
    count: u32,
    since: DateTime<Utc>,
}

impl TargetTtl {
    fn new(from: IpAddr) -> Self {
        Self { from, stored: None, now: None, stable: None }
    }

    /// Takes the answer `ttl` of the tick `tick`. Whether an event is to try: each [`TTL_EQUAL`] answers in sequence with a
    /// value that the last event does not have.
    fn answer(&mut self, ttl: u8, tick: DateTime<Utc>) -> bool {
        let e = match self.now {
            Some(e) if e.ttl == ttl => Equal { count: e.count.saturating_add(1), ..e },
            _ => Equal { ttl, count: 1, since: tick },
        };
        self.now = Some(e);
        if e.count >= TTL_EQUAL {
            self.stable = Some((ttl, e.since));
        }
        self.stored != Some(ttl) && e.count.is_multiple_of(TTL_EQUAL)
    }

    /// The event of the stable value of the target `probe`, `index`, when the last event has another one.
    fn change(&self, iface: &str, (probe, index): (EchoKind, u32)) -> Option<ReplyTtl> {
        let (ttl, tick) = self.stable.filter(|(ttl, _)| self.stored != Some(*ttl))?;
        Some(ReplyTtl { iface: iface.to_string(), probe, index, tick, ttl, before: self.stored, left_out: None })
    }
}

impl Default for PathEvents {
    fn default() -> Self {
        Self { budget: Budget::new(ECHO_EVENTS), held: None, ttls: BTreeMap::new() }
    }
}

impl Keeper {
    /// The event of the late answer `reply`, when the bound has a place for it at the monotonic time `now_ns`.
    pub(super) fn late(&mut self, reply: LateReply, now_ns: u64) -> Option<EventKind> {
        let path = self.paths.entry(reply.iface.clone()).or_default();
        if !path.budget.admit(now_ns) {
            path.held = Some(Held::Late(reply));
            return None;
        }
        path.held = None;
        Some(EventKind::LateReply(LateReply { left_out: path.budget.flush(), ..reply }))
    }

    /// The event of a TTL that changed. A change that the bound leaves out is held, and comes again after [`TTL_EQUAL`]
    /// more answers with it; each try counts.
    pub(super) fn ttl(&mut self, a: &Arrived, now_ns: u64) -> Option<EventKind> {
        let path = self.paths.entry(a.iface.clone()).or_default();
        let place = (a.at.probe, a.at.index);
        let target = path.ttls.entry(place).or_insert_with(|| TargetTtl::new(a.from));
        if target.from != a.from {
            *target = TargetTtl::new(a.from); // The value of another address says nothing about this one.
        }
        if !target.answer(a.ttl, a.tick) {
            return None;
        }
        let change = target.change(&a.iface, place)?;
        if !path.budget.admit(now_ns) {
            path.held = Some(Held::Ttl(a.from, change));
            return None;
        }
        path.held = None;
        target.stored = Some(a.ttl);
        Some(EventKind::ReplyTtl(ReplyTtl { left_out: path.budget.flush(), ..change }))
    }

    /// The held events whose count is due. Ask before the new answers of a tick.
    pub(super) fn due(&mut self, now_ns: u64) -> Vec<EventKind> {
        self.held(|b| b.due(now_ns))
    }

    /// The end of the run: every held event, and then the TTL of each target whose last event has another one. So the last
    /// event of a target has its last stable value. That is over the bound, but at most one event for each target.
    pub(super) fn flush(&mut self) -> Vec<EventKind> {
        let mut events = self.held(Budget::flush);
        for (iface, path) in &mut self.paths {
            for (place, target) in &mut path.ttls {
                if let Some(change) = target.change(iface, *place) {
                    target.stored = Some(change.ttl);
                    events.push(EventKind::ReplyTtl(change));
                }
            }
        }
        events
    }

    fn held(&mut self, mut count: impl FnMut(&mut Budget) -> Option<u64>) -> Vec<EventKind> {
        let one = |path: &mut PathEvents| {
            path.held.as_ref()?;
            // The count has the held event too, which is stored now.
            let left_out = count(&mut path.budget)?.checked_sub(1).filter(|n| *n > 0);
            Some(match path.held.take()? {
                Held::Late(reply) => EventKind::LateReply(LateReply { left_out, ..reply }),
                Held::Ttl(from, change) => {
                    if let Some(target) = path.ttls.get_mut(&(change.probe, change.index)).filter(|t| t.from == from) {
                        target.stored = Some(change.ttl);
                    }
                    EventKind::ReplyTtl(ReplyTtl { left_out, ..change })
                }
            })
        };
        self.paths.values_mut().filter_map(one).collect()
    }
}

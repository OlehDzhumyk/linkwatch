//! Which echo events of a path are stored (task 0668): one rate bound for each path, so a path that is down does not take the
//! place of another one. What the bound leaves out is counted in the next event of the path.

use super::super::limits::{ECHO_EVENTS, TTL_EQUAL};
use super::Arrived;
use crate::model::{EchoKind, EventKind, LateReply, ReplyTtl};
use lw_sense::budget::Budget;
use std::collections::BTreeMap;
use std::net::IpAddr;

#[derive(Default)]
pub(super) struct Keeper {
    paths: BTreeMap<String, PathEvents>,
}

struct PathEvents {
    budget: Budget,
    /// The last late answer that the bound left out. It carries the count when no event comes after it.
    held: Option<LateReply>,
    /// The TTL of each target.
    ttls: BTreeMap<(EchoKind, u32), TargetTtl>,
}

/// The TTL of the answers of one target.
struct TargetTtl {
    from: IpAddr,
    /// The value of the last event.
    stored: Option<u8>,
    /// Another value, and how many answers in sequence had it.
    new: Option<(u8, u32)>,
}

impl TargetTtl {
    /// Whether `ttl` is a new value that [`TTL_EQUAL`] answers in sequence had. The count then starts again.
    fn changed(&mut self, ttl: u8) -> bool {
        let equal = match self.new.take() {
            _ if self.stored == Some(ttl) => return false,
            Some((new, n)) if new == ttl => n + 1,
            _ => 1,
        };
        if equal < TTL_EQUAL {
            self.new = Some((ttl, equal));
        }
        equal >= TTL_EQUAL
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
            path.held = Some(reply);
            return None;
        }
        path.held = None;
        Some(EventKind::LateReply(LateReply { left_out: path.budget.flush(), ..reply }))
    }

    /// The event of a TTL that changed. A change that the bound leaves out comes again after [`TTL_EQUAL`] more answers.
    pub(super) fn ttl(&mut self, a: &Arrived, now_ns: u64) -> Option<EventKind> {
        let path = self.paths.entry(a.iface.clone()).or_default();
        let new = || TargetTtl { from: a.from, stored: None, new: None };
        let target = path.ttls.entry((a.at.probe, a.at.index)).or_insert_with(new);
        if target.from != a.from {
            *target = new(); // The value of another address says nothing about this one.
        }
        if !target.changed(a.ttl) || !path.budget.admit(now_ns) {
            return None;
        }
        path.held = None;
        Some(EventKind::ReplyTtl(ReplyTtl {
            iface: a.iface.clone(),
            probe: a.at.probe,
            index: a.at.index,
            ttl: a.ttl,
            before: target.stored.replace(a.ttl),
            left_out: path.budget.flush(),
        }))
    }

    /// The held answers whose count is due. Ask before the new answers of a tick.
    pub(super) fn due(&mut self, now_ns: u64) -> Vec<EventKind> {
        self.held(|b| b.due(now_ns))
    }

    /// Every held answer, at the end of the run.
    pub(super) fn flush(&mut self) -> Vec<EventKind> {
        self.held(Budget::flush)
    }

    fn held(&mut self, mut count: impl FnMut(&mut Budget) -> Option<u64>) -> Vec<EventKind> {
        let one = |path: &mut PathEvents| {
            path.held.as_ref()?;
            // The count has the held answer too, which is stored now.
            let left_out = count(&mut path.budget)?.checked_sub(1).filter(|n| *n > 0);
            path.held.take().map(|reply| EventKind::LateReply(LateReply { left_out, ..reply }))
        };
        self.paths.values_mut().filter_map(one).collect()
    }
}

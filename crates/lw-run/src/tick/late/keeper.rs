//! Which echo events of a path are stored (task 0668): one rate bound for each path, so a path that is down does not take the
//! place of another one. What the bound leaves out is counted in the next event of the path.

use super::super::limits::ECHO_EVENTS;
use crate::model::{EventKind, LateReply};
use lw_sense::budget::Budget;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Keeper {
    paths: BTreeMap<String, PathEvents>,
}

struct PathEvents {
    budget: Budget,
    /// The last late answer that the bound left out. It carries the count when no event comes after it.
    held: Option<LateReply>,
}

impl Default for PathEvents {
    fn default() -> Self {
        Self { budget: Budget::new(ECHO_EVENTS), held: None }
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

//! Bundle triggers that wait for the end of their window (task 0607). They wait here and not in a
//! task of the run: a restart of that task, a split of the session or a stop loses none of them.

use super::Trigger;
use crate::model::EvidenceLive;
use crate::{Receipt, Stored};
use chrono::{DateTime, Utc};
use std::sync::{Arc, Mutex};

/// Gives the live verdict and health mark of the moment it is called: the end of the window.
pub type LiveNow = Arc<dyn Fn() -> EvidenceLive + Send + Sync>;

/// One trigger that waits.
pub(crate) struct Later {
    trigger: Trigger,
    /// The record that the bundle belongs to: when it is not in the event list, no bundle is made.
    record: Receipt,
    live: LiveNow,
}

pub(crate) type Waiting = Arc<Mutex<Vec<Later>>>;

impl crate::StoreHandle {
    /// [`crate::StoreHandle::evidence`] at the end of the window of `trigger`, or at the close of the
    /// session when that comes first. `live` fills the live part then. Never blocks.
    pub fn evidence_at_window_end(&self, trigger: Trigger, record: Receipt, live: LiveNow) {
        add(&self.incident.later, trigger, record, live);
    }
}

pub(crate) fn add(waiting: &Waiting, trigger: Trigger, record: Receipt, live: LiveNow) {
    waiting.lock().unwrap_or_else(|e| e.into_inner()).push(Later { trigger, record, live });
}

/// Takes the triggers whose window ended at `now` (None: the session closes, so all of them).
pub(super) fn take_due(waiting: &Waiting, now: Option<DateTime<Utc>>) -> Vec<Trigger> {
    let mut all = waiting.lock().unwrap_or_else(|e| e.into_inner());
    let due = |l: &Later| now.is_none_or(|n| n >= l.trigger.window().1 && l.record.now() != Stored::Waiting);
    let (ready, rest): (Vec<Later>, Vec<Later>) = std::mem::take(&mut *all).into_iter().partition(due);
    *all = rest;
    drop(all);
    let stored = ready.into_iter().filter(|l| l.record.now() == Stored::Yes);
    stored.map(|l| Trigger { live: Some((l.live)()), ..l.trigger }).collect()
}

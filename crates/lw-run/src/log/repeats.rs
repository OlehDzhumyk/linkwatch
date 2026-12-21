//! The repeat rule of a warning that a poll can raise every round (task 0542).

use super::limits::{REPEAT_COUNT_EVERY, REPEAT_IDLE};
use std::collections::HashMap;
use std::time::Instant;
use tracing::{info, warn};

/// What the rule says about one poll.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Quiet,
    /// The first failure after a good poll: log the error.
    First,
    /// The failure goes on: log the count so far.
    Count(u64),
    /// A good poll after `n` failed ones.
    Recovered(u64),
}

/// The failed polls of one (what, path) and the time of its last poll.
struct Entry {
    failed: u64,
    last_poll: Instant,
}

/// The failing polls, by what (`"station read"`) and path. An entry that nobody polled for
/// [`REPEAT_IDLE`] is dropped: its interface went away, and a return starts a new run of failures.
#[derive(Default)]
pub(crate) struct Repeats(HashMap<(&'static str, String), Entry>);

impl Repeats {
    pub(crate) fn step_failed(&mut self, what: &'static str, iface: &str) -> Step {
        self.step_failed_at(what, iface, Instant::now())
    }

    pub(crate) fn step_failed_at(&mut self, what: &'static str, iface: &str, now: Instant) -> Step {
        let e = self.0.entry((what, iface.to_string())).or_insert(Entry { failed: 0, last_poll: now });
        if now.duration_since(e.last_poll) > REPEAT_IDLE {
            e.failed = 0;
        }
        e.last_poll = now;
        e.failed += 1;
        match e.failed {
            1 => Step::First,
            n if n.is_multiple_of(REPEAT_COUNT_EVERY) => Step::Count(n),
            _ => Step::Quiet,
        }
    }

    pub(crate) fn step_ok(&mut self, what: &'static str, iface: &str) -> Step {
        self.step_ok_at(what, iface, Instant::now())
    }

    pub(crate) fn step_ok_at(&mut self, what: &'static str, iface: &str, now: Instant) -> Step {
        match self.0.remove(&(what, iface.to_string())) {
            Some(e) if now.duration_since(e.last_poll) <= REPEAT_IDLE => Step::Recovered(e.failed),
            _ => Step::Quiet,
        }
    }

    /// A poll failed: one WARN at the first failure, then a count.
    pub(crate) fn failed(&mut self, what: &'static str, iface: &str, err: &anyhow::Error) {
        match self.step_failed(what, iface) {
            Step::First => warn!(iface, "{what} failed: {err:#}"),
            Step::Count(n) => warn!(iface, failed_polls = n, "{what} still fails: {err:#}"),
            Step::Quiet | Step::Recovered(_) => {}
        }
    }

    /// A poll worked: one INFO when it follows failures, with their count.
    pub(crate) fn ok(&mut self, what: &'static str, iface: &str) {
        if let Step::Recovered(n) = self.step_ok(what, iface) {
            info!(iface, failed_polls = n, "{what} works again");
        }
    }
}

//! The repeat rule of a warning that a poll can raise every round (task 0542).

use super::limits::{REPEAT_COUNT_EVERY, REPEAT_IDLE};
use std::collections::HashMap;
use std::time::{Duration, Instant};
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
    /// Time of the last poll since the start of the [`Repeats`].
    last_poll: Duration,
}

/// The failing polls, by what (`"station read"`) and path. An entry that nobody polled for
/// [`REPEAT_IDLE`] is dropped: its interface went away, and a return starts a new run of failures.
pub(crate) struct Repeats {
    started: Instant,
    entries: HashMap<(&'static str, String), Entry>,
}

impl Default for Repeats {
    fn default() -> Self {
        Self { started: Instant::now(), entries: HashMap::new() }
    }
}

impl Repeats {
    pub(crate) fn step_failed(&mut self, what: &'static str, iface: &str) -> Step {
        self.step_failed_at(what, iface, self.started.elapsed())
    }

    pub(crate) fn step_failed_at(&mut self, what: &'static str, iface: &str, now: Duration) -> Step {
        let e = self.entries.entry((what, iface.to_string())).or_insert(Entry { failed: 0, last_poll: now });
        if now.saturating_sub(e.last_poll) > REPEAT_IDLE {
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
        self.step_ok_at(what, iface, self.started.elapsed())
    }

    pub(crate) fn step_ok_at(&mut self, what: &'static str, iface: &str, now: Duration) -> Step {
        match self.entries.remove(&(what, iface.to_string())) {
            Some(e) if now.saturating_sub(e.last_poll) <= REPEAT_IDLE => Step::Recovered(e.failed),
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

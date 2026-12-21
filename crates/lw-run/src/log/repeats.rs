//! The repeat rule of a warning that a poll can raise every round (task 0542).

use super::error_text;
use super::limits::REPEAT_COUNT_EVERY;
use crate::model::iface_alias;
use std::collections::HashMap;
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

/// The failed polls in a row, by what (`"station read"`) and path. The poller drops the entries
/// of the paths that it no longer polls ([`Self::keep_only`]): such a path went away, and a
/// return starts a new run of failures. No clock: a poll period of a day loses no line (task 0552).
#[derive(Default)]
pub(crate) struct Repeats {
    failed: HashMap<(&'static str, String), u64>,
}

impl Repeats {
    pub(crate) fn step_failed(&mut self, what: &'static str, iface: &str) -> Step {
        let n = self.failed.entry((what, iface.to_string())).or_insert(0);
        *n += 1;
        match *n {
            1 => Step::First,
            n if n.is_multiple_of(REPEAT_COUNT_EVERY) => Step::Count(n),
            _ => Step::Quiet,
        }
    }

    pub(crate) fn step_ok(&mut self, what: &'static str, iface: &str) -> Step {
        self.failed.remove(&(what, iface.to_string())).map_or(Step::Quiet, Step::Recovered)
    }

    /// Drops the entries of every path that is not in `paths`: the paths of this round.
    pub(crate) fn keep_only(&mut self, paths: &[String]) {
        self.failed.retain(|(_, iface), _| paths.contains(iface));
    }

    /// A poll failed: one WARN at the first failure, then a count.
    pub(crate) fn failed(&mut self, what: &'static str, iface: &str, err: &anyhow::Error) {
        match self.step_failed(what, iface) {
            Step::First => warn!(iface = %iface_alias(iface), "{what} failed: {}", error_text(err)),
            Step::Count(n) => warn!(iface = %iface_alias(iface), failed_polls = n, "{what} still fails: {}", error_text(err)),
            Step::Quiet | Step::Recovered(_) => {}
        }
    }

    /// A poll worked: one INFO when it follows failures, with their count.
    pub(crate) fn ok(&mut self, what: &'static str, iface: &str) {
        if let Step::Recovered(n) = self.step_ok(what, iface) {
            info!(iface = %iface_alias(iface), failed_polls = n, "{what} works again");
        }
    }
}

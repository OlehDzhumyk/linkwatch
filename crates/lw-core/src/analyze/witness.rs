//! When the ticks of one path say nothing about it, so that it is no witness for the outage of
//! another path (docs/design/platform-signals.md 5.1 rules 4 and 5, task 0628).
//!
//! The coverage of a path holds its ticks without a result too, so the coverage alone would take the
//! path as good. A session without such ticks has two empty lists here, and nothing changes for it.

use super::stages::windows::Span;
use crate::classify::TickClass;
use chrono::{DateTime, Utc};

/// Ticks without a result in a row, by the ticks with a result on both sides (`None`: no such tick).
#[derive(Debug, Clone, Copy)]
struct Silence {
    after: Option<DateTime<Utc>>,
    before: Option<DateTime<Utc>>,
}

/// What the ticks of one path do not say, tick by tick.
#[derive(Default)]
pub(super) struct Witness {
    /// Runs of blind ticks (`classify::is_blind`): the first and the last tick.
    blind: Vec<Span>,
    /// Runs of ticks without a result.
    silent: Vec<Silence>,
    /// The last tick, and whether it was blind.
    last: Option<(DateTime<Utc>, bool)>,
    /// The last tick with a result.
    last_result: Option<DateTime<Utc>>,
    /// The clock stepped back, so the lists have no order.
    unordered: bool,
}

impl Witness {
    /// Takes the tick of the path at `ts`.
    pub(super) fn feed(&mut self, ts: DateTime<Utc>, class: TickClass, blind: bool) {
        self.unordered |= self.last.is_some_and(|(last, _)| ts < last);
        let blind_before = self.last.replace((ts, blind)).is_some_and(|(_, b)| b);
        match self.blind.last_mut() {
            Some(run) if blind && blind_before => *run = (run.0.min(ts), run.1.max(ts)),
            _ if blind => self.blind.push((ts, ts)),
            _ => {}
        }
        let open = self.silent.last_mut().filter(|s| s.before.is_none());
        if class != TickClass::NoResult {
            if let Some(run) = open {
                run.before = Some(ts);
            }
            self.last_result = Some(ts);
        } else if open.is_none() {
            self.silent.push(Silence { after: self.last_result, before: None });
        }
    }

    /// Whether the path can be a witness for the ticks from `lo` to before `hi`: it has no blind tick
    /// there (rule 4), and its ticks there are not all without a result (rule 5).
    pub(super) fn can_tell(&self, lo: DateTime<Utc>, hi: DateTime<Utc>) -> bool {
        let is_blind = |run: &Span| run.1 >= lo && run.0 < hi;
        let is_silent = |run: &Silence| run.after.is_none_or(|t| t < lo) && run.before.is_none_or(|t| t >= hi);
        if self.unordered {
            return !self.blind.iter().any(is_blind) && !self.silent.iter().any(is_silent);
        }
        let blind = self.blind.get(self.blind.partition_point(|run| run.1 < lo));
        let silent = self.silent.get(self.silent.partition_point(|run| run.before.is_some_and(|t| t < hi)));
        !blind.is_some_and(is_blind) && !silent.is_some_and(is_silent)
    }
}

#[cfg(test)]
#[path = "witness_tests.rs"]
mod tests;

//! The times in which one path gave no measurement (task 0622): no link, no probe result, or no
//! sample at all. `Coverage` counts this time; `compare` must also know when it was, because a path
//! proves a working network only while it is measured.
//!
//! Only the measured ticks (`classify::TickClass::Measured`) move the end of the known time, so one
//! rule covers each cause, and a new cause cannot be forgotten.
//!
//! The list has a bound ([`NOT_MEASURED_MAX_SPANS`]). Above it, neighbours are joined, and the
//! measured time between them counts as not measured: a loss of proof, never a false one.

use super::limits::{NOT_MEASURED_MAX_SPANS, NOT_MEASURED_MIN_TICKS};
use super::stages::windows::Span;
use crate::classify::TickClass;
use chrono::{DateTime, Duration, Utc};

/// The not-measured times of one path, tick by tick.
#[derive(Default)]
pub(super) struct NotMeasured {
    /// The earliest start of a measured tick. After a clock step back this need not be the first one.
    first: Option<DateTime<Utc>>,
    /// End of the last measured tick; after a clock step back, not later than the last tick.
    end: Option<DateTime<Utc>>,
    /// Sorted, and no two of them overlap or touch.
    spans: Vec<Span>,
}

impl NotMeasured {
    /// Takes a tick of the path at `ts`.
    pub(super) fn feed(&mut self, class: TickClass, ts: DateTime<Utc>, tick: Duration) {
        match class {
            TickClass::Measured => self.measured(ts, tick),
            TickClass::NoLink | TickClass::NoResult => self.not_measured(ts),
        }
    }

    fn measured(&mut self, ts: DateTime<Utc>, tick: Duration) {
        self.first = Some(self.first.map_or(ts, |first| first.min(ts)));
        if let Some(end) = self.end {
            self.add((end, ts), tick);
        }
        self.end = Some(ts + tick);
    }

    /// This matters only after a clock step back: the time from `ts` on had a measurement before the
    /// step, and has none now.
    fn not_measured(&mut self, ts: DateTime<Utc>) {
        self.end = self.end.map(|end| end.min(ts));
    }

    /// The times without a measurement in a session from `from` to `to`, in order.
    pub(super) fn spans(&self, (from, to): Span, tick: Duration) -> Vec<Span> {
        let mut all = Self { spans: self.spans.clone(), ..Self::default() };
        all.add((from, self.first.unwrap_or(to)), tick);
        if let Some(end) = self.end {
            all.add((end, to), tick);
        }
        all.spans
    }

    /// Adds a span when it is long enough to be no jitter of the ticks. A clock step back can put it
    /// before others.
    fn add(&mut self, (mut from, mut to): Span, tick: Duration) {
        if (to - from).as_seconds_f64() <= tick.as_seconds_f64() * NOT_MEASURED_MIN_TICKS {
            return;
        }
        if self.spans.len() >= NOT_MEASURED_MAX_SPANS {
            self.join_neighbours();
        }
        let start = self.spans.partition_point(|s| s.1 < from);
        let end = start + self.spans[start..].partition_point(|s| s.0 <= to);
        if start < end {
            from = from.min(self.spans[start].0);
            to = to.max(self.spans[end - 1].1);
        }
        self.spans.splice(start..end, [(from, to)]);
    }

    /// Joins a quarter of the spans with their next one, the pairs that make the shortest spans
    /// first. So the lost proof is spread over the session and long measured times stay.
    fn join_neighbours(&mut self) {
        let mut pairs: Vec<usize> = (1..self.spans.len()).collect();
        pairs.sort_by_key(|&i| (self.spans[i].1 - self.spans[i - 1].0, i));
        let mut in_pair = vec![false; self.spans.len()];
        let mut gone = vec![false; self.spans.len()];
        let mut left = self.spans.len() / 4;
        for i in pairs {
            if left == 0 {
                break;
            }
            if in_pair[i - 1] || in_pair[i] {
                continue;
            }
            (in_pair[i - 1], in_pair[i], gone[i]) = (true, true, true);
            self.spans[i - 1].1 = self.spans[i].1;
            left -= 1;
        }
        let mut gone = gone.into_iter();
        self.spans.retain(|_| !gone.next().unwrap_or(false));
    }
}

#[cfg(test)]
#[path = "unmeasured_tests.rs"]
mod tests;

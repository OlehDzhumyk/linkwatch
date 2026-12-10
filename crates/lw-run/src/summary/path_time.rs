//! The time of one path in one run (task 0470 r1 f3): the seconds of each tick class and the wall
//! time of its first and last tick. The span also holds the time inside the run with no tick (a
//! host suspend, a stalled tick loop, a clock step forward): it is no data, as in the report.

use chrono::{DateTime, Utc};
use lw_core::analyze::Coverage;
use lw_core::analyze::availability::PathTicks;
use std::time::Duration;

#[derive(Debug, Default)]
pub(super) struct PathTime {
    first: Option<DateTime<Utc>>,
    /// The start and the length of the last tick.
    last: Option<(DateTime<Utc>, f64)>,
    /// Seconds `[measured, no link, no result, observer]` (`Coverage::of_seconds`); a live run
    /// finds no observer time.
    pub(super) parts: [f64; 4],
}

impl PathTime {
    /// One tick of `period` at wall time `at`: its class is the counter of `after` that grew since `before`.
    pub(super) fn add(&mut self, before: &PathTicks, after: &PathTicks, at: Option<DateTime<Utc>>, period: Duration) {
        let secs = period.as_secs_f64();
        let part = if after.measured > before.measured {
            0
        } else if after.no_link > before.no_link {
            1
        } else {
            2
        };
        self.parts[part] += secs;
        if let Some(at) = at {
            self.first.get_or_insert(at);
            self.last = Some((at, secs));
        }
    }

    /// The parts of the run: the span is from the first tick to the end of the last one, as the
    /// report counts it (`analyze::coverage::span_s`); the rest is no data.
    pub(super) fn coverage(&self) -> Coverage {
        let span_s = match (self.first, self.last) {
            (Some(f), Some((l, secs))) => (l - f).num_milliseconds() as f64 / 1000.0 + secs,
            _ => 0.0,
        };
        Coverage::of_seconds(span_s, self.parts)
    }
}

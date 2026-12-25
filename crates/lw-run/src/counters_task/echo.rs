//! The counts of the echo sockets in the line of the counters (task 0668). The probes count in memory; each line takes
//! what came since the line before.

use crate::model::RunCounters;
use crate::tick::LATE_UNWATCHED;
use lw_sense::probe::WRONG_TOKENS;
use std::sync::atomic::{AtomicU64, Ordering};

/// Puts the counts since the call before into `counters`; 0 is absent.
pub(super) fn add(counters: &mut RunCounters) {
    counters.echo_wrong_token = taken(&WRONG_TOKENS);
    counters.echo_late_unwatched = taken(&LATE_UNWATCHED);
}

fn taken(count: &AtomicU64) -> Option<u64> {
    Some(count.swap(0, Ordering::Relaxed)).filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0668: each line has what came since the line before, and a line without one has no field.
    #[test]
    fn each_line_takes_the_counts_since_the_line_before() {
        let line = || {
            let mut c = RunCounters::default();
            add(&mut c);
            (c.echo_wrong_token, c.echo_late_unwatched)
        };
        line(); // What other tests of this process counted.
        WRONG_TOKENS.fetch_add(3, Ordering::Relaxed);
        LATE_UNWATCHED.fetch_add(5, Ordering::Relaxed);
        assert_eq!((line(), line()), ((Some(3), Some(5)), (None, None)));
    }
}

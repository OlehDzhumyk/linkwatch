//! The counts of the echo sockets in the line of the counters (task 0668). The probes count in memory; each line takes
//! what came since the line before.

use crate::model::RunCounters;
use lw_sense::probe::WRONG_TOKENS;
use std::sync::atomic::{AtomicU64, Ordering};

/// Puts the counts since the call before into `counters`; 0 is absent.
pub(super) fn add(counters: &mut RunCounters) {
    counters.echo_wrong_token = taken(&WRONG_TOKENS);
}

fn taken(count: &AtomicU64) -> Option<u64> {
    Some(count.swap(0, Ordering::Relaxed)).filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0668: each line has the answers since the line before, and a line without one has no field.
    #[test]
    fn each_line_takes_the_wrong_answers_since_the_line_before() {
        WRONG_TOKENS.store(0, Ordering::Relaxed);
        let line = || {
            let mut c = RunCounters::default();
            add(&mut c);
            c.echo_wrong_token
        };
        assert_eq!(line(), None);
        WRONG_TOKENS.fetch_add(3, Ordering::Relaxed);
        assert_eq!((line(), line()), (Some(3), None));
    }
}

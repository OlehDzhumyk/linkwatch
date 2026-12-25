//! The rate bound of stored events: a burst at once, then one event each period. What is over the
//! bound is counted, never lost in silence. The budget gives only counts: each caller has its own
//! budget for each group of events and makes its own `gap` event.
//!
//! Every `now_ns` is a time of `CLOCK_MONOTONIC`, never the wall clock, and must not go back from one
//! call to the next. On Linux that clock stops while the host sleeps, so a sleep earns no events.

/// The numbers of one bound. The caller keeps them in its `limits`, each with a reason.
#[derive(Debug, Clone, Copy)]
pub struct Bound {
    /// Events that can be stored at once.
    pub burst: u32,
    /// One more event can be stored each period, over 0.
    pub refill_ns: u64,
    /// Longest wait, after the first refused event, before the count of the refused events is due.
    pub report_ns: u64,
}

#[derive(Debug)]
pub struct Budget {
    bound: Bound,
    tokens: u32,
    refilled_ns: u64,
    lost: u64,
    /// Time of the first refused event that no count has reported yet.
    lost_since_ns: u64,
}

impl Budget {
    pub fn new(bound: Bound) -> Self {
        Self { bound, tokens: bound.burst, refilled_ns: 0, lost: 0, lost_since_ns: 0 }
    }

    /// Whether one event can be stored now. A refused event is counted.
    #[must_use]
    pub fn admit(&mut self, now_ns: u64) -> bool {
        self.refill(now_ns);
        if self.tokens > 0 {
            self.tokens -= 1;
            return true;
        }
        if self.lost == 0 {
            self.lost_since_ns = now_ns;
        }
        self.lost += 1;
        false
    }

    /// The count of the refused events, when it is due. Ask before the new events are admitted, and
    /// also when there are none: without a call no count comes.
    #[must_use]
    pub fn due(&mut self, now_ns: u64) -> Option<u64> {
        if now_ns.saturating_sub(self.lost_since_ns) < self.bound.report_ns {
            return None;
        }
        self.flush()
    }

    /// The count of the refused events that is not reported yet, over 0 (at the stop).
    #[must_use]
    pub fn flush(&mut self) -> Option<u64> {
        let lost = std::mem::take(&mut self.lost);
        (lost > 0).then_some(lost)
    }

    fn refill(&mut self, now_ns: u64) {
        let periods = now_ns.saturating_sub(self.refilled_ns) / self.bound.refill_ns;
        let add = u32::try_from(periods).unwrap_or(u32::MAX);
        self.tokens = self.tokens.saturating_add(add).min(self.bound.burst);
        // A full bucket earns nothing: the next period starts now.
        self.refilled_ns = if self.tokens == self.bound.burst { now_ns } else { self.refilled_ns + periods * self.bound.refill_ns };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The callers check their own numbers (`rate_tests`). Here each number of the bound differs.
    #[test]
    fn each_number_of_the_bound_has_its_own_effect() {
        let mut b = Budget::new(Bound { burst: 2, refill_ns: 10, report_ns: 25 });
        let admitted: Vec<bool> = [100, 100, 100, 109, 110, 119, 120].into_iter().map(|at| b.admit(at)).collect();
        assert_eq!(admitted, [true, true, false, false, true, false, true]);
        assert_eq!([124, 125, 126].map(|at| b.due(at)), [None, Some(3), None]);
        assert_eq!((b.admit(126), b.flush(), b.flush()), (false, Some(1), None));
    }
}

//! The DNS memory of one interface: which DNS result the classifier sees at each tick.
//!
//! DNS runs less often than ticks, so the classifier gets the latest result. The live loop
//! (`run/tick.rs`) and the replay (`analyze/reclassify.rs`) must apply the same rules, so both
//! use this one type.

use super::limits;
use crate::model::ProbeResult;

/// Latest DNS result of one interface and the count of failures in a row.
#[derive(Debug, Default, Clone)]
pub struct DnsMemory {
    last: Option<ProbeResult>,
    fails: u32,
}

impl DnsMemory {
    /// Records the DNS result of this tick (`None` = no query this tick).
    ///
    /// - A query lost while we load the link (`own_activity`: speed test or Wi-Fi scan) is our
    ///   own doing: it does not count. A good answer always counts.
    /// - Without carrier the memory is cleared: a stale result must not survive a link loss.
    pub fn record(&mut self, dns: Option<&ProbeResult>, own_activity: bool, carrier: bool) {
        if let Some(d) = dns.filter(|d| d.ok || !own_activity) {
            self.fails = if d.ok { 0 } else { self.fails + 1 };
            self.last = Some(d.clone());
        }
        if !carrier {
            *self = Self::default();
        }
    }

    /// The DNS input of the classifier: the latest result, except that a failure counts only
    /// from the [`limits::DNS_FAILS_TO_COUNT`]-th failure in a row.
    pub fn for_state(&self) -> Option<&ProbeResult> {
        match &self.last {
            Some(d) if !d.ok && self.fails < limits::DNS_FAILS_TO_COUNT => None,
            other => other.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fail() -> ProbeResult {
        ProbeResult::fail("timeout")
    }

    #[test]
    fn fs_a06_one_failure_is_not_counted_two_in_a_row_are() {
        let mut m = DnsMemory::default();
        m.record(Some(&ProbeResult::ok(5.0)), false, true);
        assert!(m.for_state().is_some_and(|d| d.ok));
        m.record(Some(&fail()), false, true);
        assert!(m.for_state().is_none(), "one failure hides the result");
        m.record(None, false, true);
        assert!(m.for_state().is_none(), "ticks without a query change nothing");
        m.record(Some(&fail()), false, true);
        assert!(m.for_state().is_some_and(|d| !d.ok), "the second failure counts");
        m.record(Some(&ProbeResult::ok(5.0)), false, true);
        assert!(m.for_state().is_some_and(|d| d.ok), "an answer resets the streak");
    }

    #[test]
    fn own_activity_hides_a_loss_but_not_an_answer() {
        let mut m = DnsMemory::default();
        m.record(Some(&fail()), true, true);
        m.record(Some(&fail()), true, true);
        assert!(m.for_state().is_none(), "lost queries during our own load are ignored");
        m.record(Some(&ProbeResult::ok(5.0)), true, true);
        assert!(m.for_state().is_some_and(|d| d.ok));
    }

    #[test]
    fn lost_carrier_clears_the_memory() {
        let mut m = DnsMemory::default();
        m.record(Some(&fail()), false, true);
        m.record(Some(&fail()), false, true);
        m.record(None, false, false);
        assert!(m.for_state().is_none());
        m.record(Some(&fail()), false, true);
        assert!(m.for_state().is_none(), "the streak starts again after the link returns");
    }
}

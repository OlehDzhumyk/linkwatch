//! The DNS memory of one interface: which DNS result the classifier sees at each tick.
//!
//! DNS runs less often than ticks, so the classifier gets the latest result. The memory is a
//! part of [`super::PathClassifier`], so the live loop (`run/tick.rs`) and the replay
//! (`analyze/reclassify.rs`) apply the same rules.

use super::limits;
use crate::model::{ProbeResult, Sample};

/// Latest DNS result of one interface and the count of failures in a row. It lives as long as
/// its classifier: one run.
#[derive(Debug, Default, Clone)]
pub(super) struct DnsMemory {
    last: Option<ProbeResult>,
    fails: u32,
}

impl DnsMemory {
    /// Records the DNS result of the tick `s` (`s.dns` is `None` when no query ran). `own` says
    /// that the monitor itself was active in the tick (`OwnActivity::any`: speed test, Wi-Fi scan
    /// or the scan tail). Call it on every tick of the interface, in time order.
    ///
    /// - A query lost during our own activity is our own doing: it does not count. A good
    ///   answer always counts.
    /// - Without carrier the memory is cleared: a stale result must not survive a link loss.
    pub(super) fn record(&mut self, s: &Sample, own: bool) {
        if let Some(d) = s.dns.as_ref().filter(|d| d.ok || !own) {
            self.fails = if d.ok { 0 } else { self.fails + 1 };
            self.last = Some(d.clone());
        }
        if !s.link.carrier {
            *self = Self::default();
        }
    }

    /// The DNS input of the classifier: the latest result, except that a failure counts only
    /// from the [`limits::DNS_FAILS_TO_COUNT`]-th failure in a row.
    pub(super) fn for_state(&self) -> Option<&ProbeResult> {
        match &self.last {
            Some(d) if !d.ok && self.fails < limits::DNS_FAILS_TO_COUNT => None,
            other => other.as_ref(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState};

    fn fail() -> ProbeResult {
        ProbeResult::fail("timeout")
    }

    /// Records one tick: its DNS result, our own activity, and the carrier.
    struct Feed {
        m: DnsMemory,
    }

    impl Feed {
        fn new() -> Self {
            Self { m: DnsMemory::default() }
        }

        fn tick(&mut self, dns: Option<ProbeResult>, own_activity: bool, carrier: bool) -> &DnsMemory {
            let s = Sample {
                iface: "wlo1".into(),
                role: IfaceRole::Wifi,
                link: LinkState { carrier, ..LinkState::default() },
                gw: None,
                isp: None,
                net: MultiResult::default(),
                tcp: None,
                dns,
                rx_delta: 0,
                tx_delta: 0,
                state: PathState::Ok,
                speedtest_active: false,
                scan_active: false,
                overrun: false,
                t: None,
                freq_mhz: None,
                pkt_delta: None,
            };
            self.m.record(&s, own_activity);
            &self.m
        }
    }

    #[test]
    fn fs_a06_one_failure_is_not_counted_two_in_a_row_are() {
        let mut f = Feed::new();
        assert!(f.tick(Some(ProbeResult::ok(5.0)), false, true).for_state().is_some_and(|d| d.ok));
        assert!(f.tick(Some(fail()), false, true).for_state().is_none(), "one failure hides the result");
        assert!(f.tick(None, false, true).for_state().is_none(), "ticks without a query change nothing");
        assert!(f.tick(Some(fail()), false, true).for_state().is_some_and(|d| !d.ok), "the second failure counts");
        assert!(f.tick(Some(ProbeResult::ok(5.0)), false, true).for_state().is_some_and(|d| d.ok), "an answer resets the streak");
    }

    #[test]
    fn own_activity_hides_a_loss_but_not_an_answer() {
        let mut f = Feed::new();
        f.tick(Some(fail()), true, true);
        assert!(f.tick(Some(fail()), true, true).for_state().is_none(), "lost queries during our own load are ignored");
        assert!(f.tick(Some(ProbeResult::ok(5.0)), true, true).for_state().is_some_and(|d| d.ok));
    }

    #[test]
    fn lost_carrier_clears_the_memory() {
        let mut f = Feed::new();
        f.tick(Some(fail()), false, true);
        f.tick(Some(fail()), false, true);
        assert!(f.tick(None, false, false).for_state().is_none());
        assert!(f.tick(Some(fail()), false, true).for_state().is_none(), "the streak starts again after the link returns");
    }
}

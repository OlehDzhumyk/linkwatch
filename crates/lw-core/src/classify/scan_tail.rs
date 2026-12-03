//! The monitor's own activity on one interface: its speed test, its Wi-Fi scan and the tail of
//! the scan (the ticks just after the last scan tick, while the radio comes back from the
//! off-channel scan). One type for the live classifier, the DNS memory and the analyzer, so the
//! live loop, the analyzer and `--reclassify` agree (tasks 0191, 0204).

use super::limits::SCAN_TAIL_HOLD_S;
use crate::model::Sample;
use chrono::{DateTime, Utc};

/// Remembers the last scan tick of one interface. Make a new one for each run: a new run starts
/// a new radio session.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanTail {
    last_scan: Option<DateTime<Utc>>,
}

/// What the monitor itself did on the interface in one tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnActivity {
    /// Our speed test loads the link.
    pub speedtest: bool,
    /// Our Wi-Fi scan runs in this tick (`Sample::scan_active`).
    pub scan: bool,
    /// The tick is at most [`SCAN_TAIL_HOLD_S`] after the last scan tick.
    pub scan_tail: bool,
}

impl OwnActivity {
    /// The scan or its tail.
    pub fn scan_or_tail(self) -> bool {
        self.scan || self.scan_tail
    }

    /// Any of our own activity: a failure or a slow answer in this tick may be our own doing.
    pub fn any(self) -> bool {
        self.speedtest || self.scan_or_tail()
    }
}

impl ScanTail {
    /// Feed one tick of the interface. Call it on every tick, in time order.
    pub fn feed(&mut self, s: &Sample, at: DateTime<Utc>) -> OwnActivity {
        OwnActivity { speedtest: s.speedtest_active, scan: s.scan_active, scan_tail: self.in_tail(s.scan_active, at) }
    }

    /// True when the tick is not a scan tick and is at most [`SCAN_TAIL_HOLD_S`] after the last
    /// scan tick. A tick before the last scan tick (a clock step back) is not in the tail.
    fn in_tail(&mut self, scan_active: bool, at: DateTime<Utc>) -> bool {
        if scan_active {
            self.last_scan = Some(at);
            return false;
        }
        self.last_scan.is_some_and(|l| {
            let after_ms = (at - l).num_milliseconds();
            after_ms >= 0 && after_ms as f64 <= SCAN_TAIL_HOLD_S * 1000.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_holds_for_the_named_time_after_the_last_scan_tick() {
        let t0 = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let at = |ms: i64| t0 + chrono::Duration::milliseconds(ms);
        let mut t = ScanTail::default();
        assert!(!t.in_tail(false, at(0)), "no scan yet");
        assert!(!t.in_tail(true, at(1000)), "a scan tick is the scan, not the tail");
        let hold_ms = (SCAN_TAIL_HOLD_S * 1000.0) as i64;
        assert!(t.in_tail(false, at(1000 + hold_ms)), "the end of the hold");
        assert!(!t.in_tail(false, at(1001 + hold_ms)), "after the hold");
        assert!(!t.in_tail(false, at(500)), "a clock step back");
    }
}

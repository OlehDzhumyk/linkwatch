//! The tail of the monitor's own Wi-Fi scan: the ticks just after the last scan tick, while the
//! radio comes back from the off-channel scan. One type for the live classifier and the analyzer,
//! so the live loop and `--reclassify` agree (task 0191).

use crate::analyze::limits::SCAN_TAIL_HOLD_S;
use chrono::{DateTime, Utc};

/// Remembers the last scan tick of one interface.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScanTail {
    last_scan: Option<DateTime<Utc>>,
}

impl ScanTail {
    /// Feed one tick of the interface. Returns true when the tick is a scan tick or is at most
    /// [`SCAN_TAIL_HOLD_S`] after the last scan tick. A tick before the last scan tick (a clock
    /// step back) is not in the tail.
    pub fn feed(&mut self, scan_active: bool, at: DateTime<Utc>) -> bool {
        if scan_active {
            self.last_scan = Some(at);
            return true;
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
        assert!(!t.feed(false, at(0)), "no scan yet");
        assert!(t.feed(true, at(1000)), "a scan tick");
        let hold_ms = (SCAN_TAIL_HOLD_S * 1000.0) as i64;
        assert!(t.feed(false, at(1000 + hold_ms)), "the end of the hold");
        assert!(!t.feed(false, at(1001 + hold_ms)), "after the hold");
        assert!(!t.feed(false, at(500)), "a clock step back");
    }
}

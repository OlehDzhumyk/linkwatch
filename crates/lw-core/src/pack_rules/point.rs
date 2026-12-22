//! How good a measuring point of a pack is (tasks 0348, 0367). The pack writes the word.

use super::limits;
use crate::compare::SessionRow;
use crate::limits::{is_high_retry_rate, is_weak_signal};
use crate::model::limits::{GOOD_AVAILABILITY_PCT, POOR_AVAILABILITY_PCT};
use crate::verdict::SignalLimit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointStatus {
    Good,
    Degraded,
    Poor,
}

/// The status of a point, or `None` when it has no measured time: its numbers are zeros nobody
/// measured.
#[must_use]
pub fn point_status(row: &SessionRow) -> Option<PointStatus> {
    row.measured.then(|| {
        if is_poor(row) {
            PointStatus::Poor
        } else if is_degraded(row) {
            PointStatus::Degraded
        } else {
            PointStatus::Good
        }
    })
}

fn is_poor(row: &SessionRow) -> bool {
    row.availability_pct < POOR_AVAILABILITY_PCT
        || row.outages_per_h >= limits::POOR_OUTAGES_PER_H
        || row.signal_med.is_some_and(is_weak_signal)
}

fn is_degraded(row: &SessionRow) -> bool {
    row.availability_pct < GOOD_AVAILABILITY_PCT
        || row.outages_per_h >= limits::DEGRADED_OUTAGES_PER_H
        || row.micro_per_h >= limits::DEGRADED_MICRO_PER_H
        || row.signal_med.is_some_and(SignalLimit::is_degraded_signal)
        || row.retry_rate_per_min.is_some_and(is_high_retry_rate)
        || row.loaded_net_rtt_med.is_some_and(|r| r >= limits::SLOW_LOADED_RTT_MS)
}

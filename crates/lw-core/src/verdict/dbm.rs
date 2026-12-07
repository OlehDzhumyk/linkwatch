//! The one way to print a Wi-Fi signal (task 0293 r1 f5): a reader who applies the weak limit to
//! the printed number gets the answer of `limits::is_weak_signal` for the measured one.

use super::limits::ABOVE_WEAK_PRINT_STEP_DB;
use crate::limits::{WEAK_SIGNAL_DBM, is_weak_signal};

/// A signal in dBm, without the unit: whole dBm, except where rounding would move a signal that
/// is not weak onto the weak limit. Such a value gets one decimal (-74.6 prints as -74.6).
pub fn printed_dbm(dbm: f64) -> String {
    let whole = format!("{dbm:.0}");
    if is_weak_signal(dbm) || !whole.parse().is_ok_and(is_weak_signal) {
        return whole;
    }
    // A value just above the limit would round onto it with one decimal too.
    format!("{:.1}", dbm.max(WEAK_SIGNAL_DBM + ABOVE_WEAK_PRINT_STEP_DB))
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0377: the UI copy `printedDbm` (src/web/ui/src/status.ts) is checked against the same
    /// table in src/web/ui/test/views.mjs, so a change of either rule fails one of the two tests.
    /// The table stays beside the UI test (review 0377 r1 f1): the workspace is not published
    /// (`publish = false`), every build and CI step has the whole tree, and lw-core tests already
    /// read UI files (`analyze/attribution_tests.rs`, the locale files).
    #[test]
    fn printed_dbm_gives_the_strings_of_the_shared_parity_table() {
        let table: serde_json::Value = serde_json::from_str(include_str!("../../../../src/web/ui/test/dbm-parity.json")).unwrap();
        assert_eq!(table["weak_dbm"].as_f64(), Some(WEAK_SIGNAL_DBM), "the table and the weak limit");
        let rows = table["rows"].as_array().unwrap();
        assert!(rows.len() >= 4, "{rows:?}");
        for row in rows {
            let (dbm, want) = (row[0].as_f64().unwrap(), row[1].as_str().unwrap());
            assert_eq!(printed_dbm(dbm), want, "{dbm}");
        }
    }
}

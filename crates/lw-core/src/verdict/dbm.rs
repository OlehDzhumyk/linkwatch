//! The one way to print a Wi-Fi signal (task 0293 r1 f5): a reader who applies the weak limit to
//! the printed number gets the answer of `limits::is_weak_signal` for the measured one.

use super::limits::BESIDE_LIMIT_PRINT_STEP_DB;
use crate::limits::{WEAK_SIGNAL_DBM, is_weak_signal};
use crate::model::limits::DEGRADED_SIGNAL_DBM;

/// A signal limit that a reader applies to the printed number: the weak limit (`-75` and weaker)
/// or the degraded limit (below `-67`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalLimit {
    Weak,
    Degraded,
}

impl SignalLimit {
    /// Whether a signal is too weak for a good point: below the degraded limit; the limit itself is
    /// still good. The one rule for a printed signal and for the status of a pack point
    /// (`pack_rules::point`).
    pub(crate) fn is_degraded_signal(dbm: f64) -> bool {
        dbm < DEGRADED_SIGNAL_DBM
    }

    fn dbm(self) -> f64 {
        match self {
            Self::Weak => WEAK_SIGNAL_DBM,
            Self::Degraded => DEGRADED_SIGNAL_DBM,
        }
    }

    /// Whether a signal is on the flagged side of the limit; the limit itself counts as weak,
    /// not as degraded (`is_weak_signal`, [`Self::is_degraded_signal`]).
    fn flags(self, dbm: f64) -> bool {
        match self {
            Self::Weak => is_weak_signal(dbm),
            Self::Degraded => Self::is_degraded_signal(dbm),
        }
    }
}

/// A signal in dBm, without the unit, for the weak limit: whole dBm, except where rounding would
/// move a signal that is not weak onto the weak limit. Such a value gets one decimal (-74.6
/// prints as -74.6).
pub fn printed_dbm(dbm: f64) -> String {
    printed_dbm_for(dbm, SignalLimit::Weak)
}

/// The one rounding rule: a reader who applies `limit` to the printed number gets the answer for
/// the measured one. Whole dBm, except where rounding would move the signal across the limit;
/// such a value gets one decimal (-67.4 against the degraded limit prints as -67.4, not -67).
pub fn printed_dbm_for(dbm: f64, limit: SignalLimit) -> String {
    let whole = format!("{dbm:.0}");
    if whole.parse().map_or(true, |w| limit.flags(w) == limit.flags(dbm)) {
        return whole;
    }
    // A value just beside the limit would round onto it with one decimal too: keep a step away.
    let edge = limit.dbm();
    let step = BESIDE_LIMIT_PRINT_STEP_DB;
    let shown = if limit.flags(dbm) { dbm.min(edge - step) } else { dbm.max(edge + step) };
    format!("{shown:.1}")
}

/// The signal of a point next to its status word: the printed value reads right against the
/// limit that is nearer to it (the weak and the degraded limits are 8 dB apart).
pub fn printed_point_dbm(dbm: f64) -> String {
    let limit = if (dbm - DEGRADED_SIGNAL_DBM).abs() < (dbm - WEAK_SIGNAL_DBM).abs() { SignalLimit::Degraded } else { SignalLimit::Weak };
    printed_dbm_for(dbm, limit)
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

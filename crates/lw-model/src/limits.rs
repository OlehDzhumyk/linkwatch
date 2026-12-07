//! Thresholds that the core and a crate which may not depend on the core (an extension) both use,
//! and thresholds that a surface shares with the web UI. A threshold that only the core and the
//! support pack use stays in `lw_core::limits`.

/// A path with this availability (percent) or more is good; below it, it is not. Owner decision
/// 2026-12-07 (task 0348): one band for the support pack and the web UI. 99.9 % is at most
/// 3.6 s down each hour. `src/web/ui/src/status.ts` (`availTone`) keeps a copy until task 0347
/// gives the UI the value in a binding.
pub const GOOD_AVAILABILITY_PCT: f64 = 99.9;

/// Wi-Fi at this signal or weaker is weak. Common rule of thumb: Wi-Fi gets unreliable at
/// -75 dBm or weaker. Engineering estimate.
pub const WEAK_SIGNAL_DBM: f64 = -75.0;

/// Whether a Wi-Fi signal (dBm) is weak. The limit itself counts as weak (`<=`): the rule of
/// thumb says "-75 dBm or weaker", and the attribution, which decides between a Wi-Fi cause and
/// network blame, always compared this way. The headline, the support pack and the advisor use
/// this function, so at exactly -75 dBm they agree.
#[must_use]
pub fn is_weak_signal(dbm: f64) -> bool {
    dbm <= WEAK_SIGNAL_DBM
}

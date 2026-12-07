//! Thresholds that more than one part of the core and the support pack use, each with one
//! predicate, so that no two places can compare against the same value in different ways
//! (task 0293). The thresholds of one module only stay in that module's own `limits`.

/// Wi-Fi at this signal or weaker is weak. Common rule of thumb: Wi-Fi gets unreliable at
/// -75 dBm or weaker. Engineering estimate.
pub const WEAK_SIGNAL_DBM: f64 = -75.0;

/// Whether a Wi-Fi signal (dBm) is weak. The limit itself counts as weak (`<=`): the rule of
/// thumb says "-75 dBm or weaker", and the attribution, which decides between a Wi-Fi cause and
/// network blame, always compared this way. The headline and the support pack use this
/// function, so at exactly -75 dBm they agree.
#[must_use]
pub fn is_weak_signal(dbm: f64) -> bool {
    dbm <= WEAK_SIGNAL_DBM
}

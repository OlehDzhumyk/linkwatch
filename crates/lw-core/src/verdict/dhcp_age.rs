//! How old the last DHCP server change is when a live outage begins (tasks 0291, 0336). A change
//! long before the outage does not explain it; a recent change may (a rogue router that answers
//! as gateway and forwards nothing), so it keeps the DHCP headline.
//!
//! The outage start comes from the analyzer (`Report::outage_start`), not from the monitor's
//! `verdict_since`: that time resets on every change of the verdict kind and on a monitor
//! restart, and a reset makes a recent change look old.

use super::limits::DHCP_CHANGE_OLD_S;
use crate::analyze::Report;

/// Seconds from the last DHCP server change (`Report::last_dhcp_server_change`) to the start of
/// the outage that is open at the end of `r` (`Report::outage_start`, set by the analyzer). Negative
/// when the change came after the outage began. None when either time is not known: no change,
/// or no outage open at the end of the data.
pub(super) fn change_lead_s(r: &Report) -> Option<i64> {
    r.last_dhcp_server_change.zip(r.outage_start).map(|(at, since)| (since - at).num_seconds())
}

/// The DHCP server change came more than [`DHCP_CHANGE_OLD_S`] before the live outage began
/// (`lead_s` from [`change_lead_s`]). False when the lead is not known: the DHCP headline stays
/// when the age is not sure.
pub(super) fn is_old(lead_s: Option<i64>) -> bool {
    lead_s.is_some_and(|s| s > DHCP_CHANGE_OLD_S)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_old_only_beyond_the_limit_and_with_a_known_lead() {
        assert!(is_old(Some(DHCP_CHANGE_OLD_S + 1)));
        assert!(!is_old(Some(DHCP_CHANGE_OLD_S)));
        assert!(!is_old(Some(-30)), "a change after the outage began");
        assert!(!is_old(None));
    }
}

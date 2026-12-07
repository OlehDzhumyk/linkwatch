//! How old the last DHCP server change is when a live outage begins (tasks 0291, 0336). A change
//! long before the outage does not explain it; a recent change may (a rogue router that answers
//! as gateway and forwards nothing), so it keeps the DHCP headline.
//!
//! The outage start comes from the recorded episodes, not from the monitor's `verdict_since`:
//! that time resets on every change of the verdict kind and on a monitor restart, and a reset
//! makes a recent change look old.

use super::limits::DHCP_CHANGE_OLD_S;
use crate::analyze::{Episode, MonitorGap, Report};
use chrono::{DateTime, TimeDelta, Utc};

/// The start of the outage that is open at the end of `r`: the earliest start of the episodes
/// still open at `r.to` (their last bad tick is at most one tick before it), each followed back
/// across monitor gaps ([`first_start`]). None when no episode is open: then the age is not known.
pub(super) fn outage_start(r: &Report) -> Option<DateTime<Utc>> {
    let to = r.to?;
    let tick = tick(r);
    r.episodes.iter().filter(|e| e.end + tick >= to).map(|e| first_start(r, e)).min()
}

fn tick(r: &Report) -> TimeDelta {
    TimeDelta::milliseconds((r.tick_s * 1000.0).round() as i64)
}

/// The start of the outage of `ep` on its path, across monitor gaps: when `ep` starts right
/// after a named gap ([`MonitorGap::may_end_at`]) and an episode of the same path was still bad
/// when the gap began, the outage began with that episode. The gap is read from the report, so
/// this holds for every attribution (the ADR 0011 blind skips observer findings). A wrong link
/// can only make the start earlier, which keeps the DHCP headline.
fn first_start<'a>(r: &'a Report, mut ep: &'a Episode) -> DateTime<Utc> {
    while let Some(before) = r.named_gaps.iter().filter(|g| g.may_end_at(ep.start)).find_map(|g| bad_into(r, ep, g)) {
        ep = before;
    }
    ep.start
}

/// The episode of the path of `ep` that was still bad when the gap `g` began: it ends (one tick
/// after its last bad tick) no earlier than the gap begin, and it starts before `ep`.
fn bad_into<'a>(r: &'a Report, ep: &Episode, g: &MonitorGap) -> Option<&'a Episode> {
    let tick = tick(r);
    r.episodes.iter().find(|p| p.iface == ep.iface && p.start < ep.start && p.end <= ep.start && p.end + tick >= g.begin())
}

/// Seconds from the last DHCP server change (`Report::last_dhcp_server_change`) to the start of
/// the outage that is open at the end of `r` ([`outage_start`]). Negative when the change came
/// after the outage began. None when either time is not known.
pub(super) fn change_lead_s(r: &Report) -> Option<i64> {
    r.last_dhcp_server_change.zip(outage_start(r)).map(|(at, since)| (since - at).num_seconds())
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

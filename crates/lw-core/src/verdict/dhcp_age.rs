//! How old the last DHCP server change is when a live outage begins (tasks 0291, 0336). A change
//! long before the outage does not explain it; a recent change may (a rogue router that answers
//! as gateway and forwards nothing), so it keeps the DHCP headline.
//!
//! The outage start comes from the recorded episodes, not from the monitor's `verdict_since`:
//! that time resets on every change of the verdict kind and on a monitor restart, and a reset
//! makes a recent change look old.

use super::evidence::is_dhcp_server_change;
use super::limits::DHCP_CHANGE_OLD_S;
use crate::analyze::{Episode, Report, SECURITY_EVENT_TIME_FMT};
use chrono::{DateTime, Datelike, NaiveDateTime, TimeDelta, TimeZone, Utc};

/// The time of the last DHCP server change of `r`. A security event line starts with its time
/// as [`SECURITY_EVENT_TIME_FMT`] (`MM-DD HH:MM:SS`) in the time zone of the session;
/// the year comes from the session span. None when no change is listed, or when one change line
/// does not give its time: then nothing proves that the last change is old.
pub(super) fn last_change(r: &Report) -> Option<DateTime<Utc>> {
    let mut last = None;
    for line in r.security_events.iter().filter(|e| is_dhcp_server_change(e)) {
        last = last.max(Some(event_time(line, r)?));
    }
    last
}

/// The start of the outage that is open at the end of `r`: the earliest start of the episodes
/// still open at `r.to` (their last bad tick is at most one tick before it). An episode cut at its
/// start by a monitor gap (ADR 0011) continues the previous episode of its path, so the start
/// survives a monitor restart. None when no episode is open: then the age is not known.
pub(super) fn outage_start(r: &Report) -> Option<DateTime<Utc>> {
    let to = r.to?;
    let tick = TimeDelta::milliseconds((r.tick_s * 1000.0).round() as i64);
    r.episodes.iter().filter(|e| e.end + tick >= to).map(|e| first_start(r, e)).min()
}

/// The start of the first episode in the chain of `ep` across monitor gaps. A wrong link can only
/// make the start earlier, which keeps the DHCP headline.
fn first_start<'a>(r: &'a Report, mut ep: &'a Episode) -> DateTime<Utc> {
    while ep.is_cut_at_start() {
        let before = r.episodes.iter().filter(|p| p.iface == ep.iface && p.end <= ep.start && p.start < ep.start).max_by_key(|p| p.end);
        match before {
            Some(p) => ep = p,
            None => break,
        }
    }
    ep.start
}

/// The time of one event line: of the years of the session span, the one that puts it nearest
/// to the span (a session can cross a new year).
fn event_time(line: &str, r: &Report) -> Option<DateTime<Utc>> {
    let stamp = line.get(.."MM-DD HH:MM:SS".len())?;
    let (from, to, tz) = (r.from?, r.to?, r.tz());
    let years = from.with_timezone(&tz).year()..=to.with_timezone(&tz).year();
    let outside = |t: DateTime<Utc>| {
        if t < from {
            from - t
        } else if t > to {
            t - to
        } else {
            TimeDelta::zero()
        }
    };
    years
        .filter_map(|y| NaiveDateTime::parse_from_str(&format!("{y}-{stamp}"), &format!("%Y-{SECURITY_EVENT_TIME_FMT}")).ok())
        .filter_map(|n| tz.from_local_datetime(&n).single())
        .map(|t| t.with_timezone(&Utc))
        .min_by_key(|t| outside(*t))
}

/// Seconds from the last DHCP server change ([`last_change`]) to the start of the outage that
/// is open at the end of `r` ([`outage_start`]). Negative when the change came after the outage
/// began. None when either time is not known.
pub(super) fn change_lead_s(r: &Report) -> Option<i64> {
    last_change(r).zip(outage_start(r)).map(|(at, since)| (since - at).num_seconds())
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

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn the_time_of_a_change_line_comes_from_the_session_zone_and_span() {
        // A session over a new year at UTC+02:00: the local new year is 22:00 UTC.
        let mut r = Report { from: Some(at("2026-12-31T20:00:00Z")), to: Some(at("2027-01-01T02:00:00Z")), ..Default::default() };
        r.tz_offset_s = 2 * 3600;
        let line = |stamp: &str| format!("{stamp} [high] rogue_gateway (eth0): DHCP server changed from 192.0.2.1 to 192.0.2.9");
        r.security_events = vec![line("12-31 23:00:00"), line("01-01 01:30:00")];
        assert_eq!(last_change(&r), Some(at("2026-12-31T23:30:00Z")), "the later change, in the next year");
        // A changed gateway IP is no DHCP change.
        r.security_events.push("01-01 03:00:00 [high] rogue_gateway (eth0): default gateway changed from 192.0.2.1 to 192.0.2.9".into());
        assert_eq!(last_change(&r), Some(at("2026-12-31T23:30:00Z")));
        // One change line without its time: the age of the last change is not known.
        r.security_events.push("12:00:00 [high] rogue_gateway (eth0): DHCP server changed from 192.0.2.9 to 192.0.2.1".into());
        assert_eq!(last_change(&r), None);
        // No session span: no year.
        let r = Report { security_events: vec![line("01-01 01:30:00")], ..Default::default() };
        assert_eq!(last_change(&r), None);
    }

    #[test]
    fn a_change_is_old_only_beyond_the_limit_and_with_a_known_lead() {
        assert!(is_old(Some(DHCP_CHANGE_OLD_S + 1)));
        assert!(!is_old(Some(DHCP_CHANGE_OLD_S)));
        assert!(!is_old(Some(-30)), "a change after the outage began");
        assert!(!is_old(None));
    }
}

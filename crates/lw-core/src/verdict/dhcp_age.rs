//! How old the last DHCP server change is when a live outage begins (task 0291). A change long
//! before the outage does not explain it; a recent change may (a rogue router that answers as
//! gateway and forwards nothing), so it keeps the DHCP headline.

use super::evidence::is_dhcp_server_change;
use super::limits::DHCP_CHANGE_OLD_S;
use crate::analyze::Report;
use chrono::{DateTime, Datelike, NaiveDateTime, TimeDelta, TimeZone, Utc};

/// The time of the last DHCP server change of `r`. A security event line starts with its time
/// as `MM-DD HH:MM:SS` in the time zone of the session (`analyze::stages::context::notices`);
/// the year comes from the session span. None when no change is listed, or when one change line
/// does not give its time: then nothing proves that the last change is old.
pub(super) fn last_change(r: &Report) -> Option<DateTime<Utc>> {
    let mut last = None;
    for line in r.security_events.iter().filter(|e| is_dhcp_server_change(e)) {
        last = last.max(Some(event_time(line, r)?));
    }
    last
}

/// The time of one event line: of the years of the session span, the one that puts it nearest
/// to the span (a session can cross a new year).
fn event_time(line: &str, r: &Report) -> Option<DateTime<Utc>> {
    let stamp = line.get(..14)?;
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
        .filter_map(|y| NaiveDateTime::parse_from_str(&format!("{y}-{stamp}"), "%Y-%m-%d %H:%M:%S").ok())
        .filter_map(|n| tz.from_local_datetime(&n).single())
        .map(|t| t.with_timezone(&Utc))
        .min_by_key(|t| outside(*t))
}

/// The DHCP server change came more than [`DHCP_CHANGE_OLD_S`] before the live outage began.
/// False when either time is not known: the DHCP headline stays when the age is not sure.
pub(super) fn is_old(changed_at: Option<DateTime<Utc>>, outage_since: Option<DateTime<Utc>>) -> bool {
    changed_at.zip(outage_since).is_some_and(|(at, since)| (since - at).num_seconds() > DHCP_CHANGE_OLD_S)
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
    fn a_change_is_old_only_beyond_the_limit_and_with_both_times() {
        let since = at("2026-12-01T12:00:00Z");
        let before = |s: i64| Some(since - TimeDelta::seconds(s));
        assert!(is_old(before(DHCP_CHANGE_OLD_S + 1), Some(since)));
        assert!(!is_old(before(DHCP_CHANGE_OLD_S), Some(since)));
        assert!(!is_old(before(-30), Some(since)), "a change after the outage began");
        assert!(!is_old(None, Some(since)));
        assert!(!is_old(before(3600), None));
    }
}

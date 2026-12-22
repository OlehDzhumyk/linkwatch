//! Time windows around an episode, and the sorted-slice lookups that use them.
//! Used by the `facts`, `context` and `cross_path` stages, and by `analyze::busy`.

use super::super::*;

/// Host alerts (driver reset, throttling, low memory) count from this long before the episode.
pub const HOST_NEAR_BEFORE_S: i64 = 30;
/// Host alerts count up to this long after the episode ends (a reset can lag the loss).
pub const HOST_NEAR_AFTER_S: i64 = 15;
/// An AP-initiated disconnect or timeout this close to an episode explains it.
pub(super) const AP_DISCONNECT_WINDOW_S: i64 = 15;
/// Router (DOCSIS) log lines this close to an episode are shown and count as router evidence.
pub(super) const ROUTER_LOG_WINDOW_S: i64 = 120;
/// A host suspend gap this close to an episode means the observer slept.
pub(super) const SUSPEND_WINDOW_S: i64 = 10;
/// A clock jump this close to an episode makes timing unreliable.
pub(super) const CLOCK_JUMP_WINDOW_S: i64 = 5;
/// A channel change shortly before the loss is a likely cause; a little after is tolerated.
pub(super) const CHANNEL_CHANGE_BEFORE_S: i64 = 15;
pub(super) const CHANNEL_CHANGE_AFTER_S: i64 = 5;
/// A roam shortly before the loss is a likely cause; a little after is tolerated.
pub(super) const ROAM_BEFORE_S: i64 = 10;
pub(super) const ROAM_AFTER_S: i64 = 5;
/// A change that only a poll saw (`not_before`: roam, reconnect, channel change) matches by its
/// window, from the last poll to the event. A longer window matches only by its event time (polls
/// that failed for a long time say too little about when the change came). Four times the default station poll (`wifi_s`
/// 30 s) leaves room for slow or failed polls; a longer window says too little about the time.
pub(super) const POLL_WINDOW_MAX_S: i64 = 120;
/// A carrier loss on the interface this close to the episode is its cause.
pub(super) const CARRIER_LOSS_WINDOW_S: i64 = 5;
/// A router reboot this close to an episode explains it (router uptime is polled slowly).
pub(super) const ROUTER_REBOOT_WINDOW_S: i64 = 60;
/// A router WAN-down sample this close to an episode explains it.
pub(in crate::analyze) const ROUTER_WAN_DOWN_WINDOW_S: i64 = 30;
/// Signal and busy-channel medians use samples this far around an episode.
pub(in crate::analyze) const SIGNAL_WINDOW_S: i64 = 60;
/// A speed test that started this long before the context window can still load the link.
pub(super) const SPEEDTEST_LEAD_S: i64 = 40;
/// LAN device activity is compared over this window around an episode.
pub(super) const LAN_WINDOW_S: i64 = 600;
/// Backfill an episode band from a Wi-Fi frequency reading at most this far from its middle.
pub(super) const BAND_BACKFILL_S: i64 = 120;
/// Local hours that count as evening.
pub(in crate::analyze) const EVENING_HOURS: std::ops::Range<usize> = 18..24;

/// A router log line at `ts` is near the span `lo..=hi` (an episode or a context window): it is
/// at most [`ROUTER_LOG_WINDOW_S`] before `lo` or after `hi`. The one rule for the facts stage,
/// the context stage and the support report.
pub fn router_log_near(ts: DateTime<Utc>, lo: DateTime<Utc>, hi: DateTime<Utc>) -> bool {
    ts >= lo - Duration::seconds(ROUTER_LOG_WINDOW_S) && ts <= hi + Duration::seconds(ROUTER_LOG_WINDOW_S)
}

/// Slice of a time-sorted vector with `lo <= t <= hi` (both ends inclusive), by binary search.
pub(in crate::analyze) fn in_window<T>(v: &[(DateTime<Utc>, T)], lo: DateTime<Utc>, hi: DateTime<Utc>) -> &[(DateTime<Utc>, T)] {
    let a = v.partition_point(|(t, _)| *t < lo);
    let b = v.partition_point(|(t, _)| *t <= hi);
    &v[a..b.max(a)]
}

/// The events of the time-sorted `events` whose span (`EventKind::span`: the event time, or the
/// window of a change that a poll saw, at most [`POLL_WINDOW_MAX_S`] long) touches `lo..=hi`.
pub(super) fn span_in_window(
    events: &[(DateTime<Utc>, EventKind)],
    lo: DateTime<Utc>,
    hi: DateTime<Utc>,
) -> impl Iterator<Item = &(DateTime<Utc>, EventKind)> {
    in_window(events, lo, hi + Duration::seconds(POLL_WINDOW_MAX_S)).iter().filter(move |(t, ev)| {
        let (from, to) = ev.span(*t);
        let from = if to - from > Duration::seconds(POLL_WINDOW_MAX_S) { to } else { from };
        from <= hi && to >= lo
    })
}

/// Same as [`in_window`] for a sorted vector of bare timestamps.
pub(super) fn in_window_times(v: &[DateTime<Utc>], lo: DateTime<Utc>, hi: DateTime<Utc>) -> &[DateTime<Utc>] {
    let a = v.partition_point(|t| *t < lo);
    let b = v.partition_point(|t| *t <= hi);
    &v[a..b.max(a)]
}

/// A time span: start and end.
pub(in crate::analyze) type Span = (DateTime<Utc>, DateTime<Utc>);

/// One of the sorted `spans`, which do not overlap, has a moment in `lo..=hi` (both ends inclusive).
pub(in crate::analyze) fn touches_span(spans: &[Span], lo: DateTime<Utc>, hi: DateTime<Utc>) -> bool {
    lo <= hi && spans.get(spans.partition_point(|s| s.1 < lo)).is_some_and(|s| s.0 <= hi)
}

/// The `spans` that overlap the time `(start, end)` of an episode, in order. `bounds` gives
/// (start, end) of a span. The spans of one path are sorted and do not overlap (stage `ingest`
/// starts a new span only after the end of the last one), so their ends rise too: two binary
/// searches find the first and the end of the overlap, not one pass over all spans of the
/// session per episode.
pub(super) fn overlapping<T>(spans: &[T], (start, end): Span, bounds: impl Fn(&T) -> Span) -> impl Iterator<Item = &T> {
    let from = spans.partition_point(|sp| bounds(sp).1 <= start);
    let to = from + spans[from..].partition_point(|sp| bounds(sp).0 < end);
    spans[from..to].iter()
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::t0;
    use super::*;

    fn at(s: i64) -> DateTime<Utc> {
        t0() + Duration::seconds(s)
    }

    #[test]
    fn window_includes_both_ends() {
        let v: Vec<(DateTime<Utc>, u8)> = (0..10).map(|i| (at(i), i as u8)).collect();
        let got: Vec<u8> = in_window(&v, at(3), at(5)).iter().map(|(_, x)| *x).collect();
        assert_eq!(got, vec![3, 4, 5]);
    }

    #[test]
    fn window_outside_or_inverted_is_empty() {
        let v: Vec<(DateTime<Utc>, u8)> = (0..5).map(|i| (at(i), i as u8)).collect();
        assert!(in_window(&v, at(10), at(20)).is_empty());
        assert!(in_window(&v, at(4), at(1)).is_empty());
        assert!(in_window::<u8>(&[], at(0), at(1)).is_empty());
    }

    #[test]
    fn a_change_seen_by_a_poll_matches_by_its_window() {
        let roam = |t: i64, nb: Option<i64>| {
            (at(t), EventKind::Roam { iface: "wlo1".into(), from_bssid: None, to_bssid: None, not_before: nb.map(at) })
        };
        let found = |evs: &[(DateTime<Utc>, EventKind)]| span_in_window(evs, at(1), at(19)).count();
        let found_100 = |evs: &[(DateTime<Utc>, EventKind)]| span_in_window(evs, at(100), at(104)).count();
        assert_eq!(found(&[roam(30, None)]), 0, "an exact time after the span");
        assert_eq!(found(&[roam(30, Some(0))]), 1, "a poll window from 0 s to 30 s touches 1..19 s");
        assert_eq!(found(&[roam(30, Some(20))]), 0, "the window starts after the span");
        assert_eq!(found(&[roam(0, None)]), 0, "an exact time before the span");
        assert_eq!(found(&[roam(10, None)]), 1, "an exact time in the span");
        assert_eq!(found(&[roam(19 + POLL_WINDOW_MAX_S + 1, Some(0))]), 0, "a window longer than the search");
        // Review 0286 M2: polls failed from 0 s to 220 s; the window is too long to place the roam.
        assert_eq!(found_100(&[roam(220, Some(0))]), 0, "a 220 s window matches only by its event time");
        assert_eq!(found_100(&[roam(220, Some(100))]), 1, "a window of POLL_WINDOW_MAX_S still matches");
    }

    #[test]
    fn bare_timestamps_use_the_same_rule() {
        let v: Vec<DateTime<Utc>> = (0..10).map(at).collect();
        assert_eq!(in_window_times(&v, at(2), at(2)), &[at(2)]);
        assert_eq!(in_window_times(&v, at(8), at(30)).len(), 2);
    }

    #[test]
    fn overlapping_spans_are_found_without_a_pass_over_all_of_them() {
        // 10 000 spans of 30 s every minute.
        let spans: Vec<(DateTime<Utc>, DateTime<Utc>)> =
            (0..10_000).map(|i| (t0() + Duration::seconds(60 * i), t0() + Duration::seconds(60 * i + 30))).collect();
        let calls = std::cell::Cell::new(0);
        let found = |a: i64, b: i64| {
            calls.set(0);
            let bounds = |(s, e): &(DateTime<Utc>, DateTime<Utc>)| {
                calls.set(calls.get() + 1);
                (*s, *e)
            };
            (overlapping(&spans, (at(a), at(b)), bounds).count(), calls.get())
        };
        assert_eq!(found(60 * 5_000 + 10, 60 * 5_000 + 20).0, 1, "inside one span");
        assert_eq!(found(60 * 5_000 + 30, 60 * 5_000 + 60).0, 0, "between two spans: touching is not overlap");
        assert_eq!(found(60 * 5_000 + 20, 60 * 5_003 + 10).0, 4, "across four spans");
        assert_eq!(found(-100, 0).0, 0, "before all of them");
        assert_eq!(found(60 * 10_000, 60 * 10_001).0, 0, "after all of them");
        assert!(found(60 * 7_000 + 10, 60 * 7_000 + 20).1 < 100, "binary search: a few calls, not 10 000");
    }
}

//! The stored lines of a window, read from the day files of the session (never from the writer's
//! memory), and the days of the window that are gone.

use crate::model::{Envelope, EvidenceNotSeen, NotSeenWhy, Stream};
use chrono::{DateTime, Days, NaiveDate, Utc};
use std::collections::BTreeSet;
use std::path::Path;

/// The streams that a bundle copies. Speed results are not part of a bundle (ADR 0018 D3).
const STREAMS: [Stream; 4] = [Stream::Samples, Stream::Events, Stream::Wifi, Stream::Host];

/// Every line of the bundle streams with `from <= ts <= to`, in time order (stored `ts` decide,
/// also across a clock step).
pub(crate) fn lines(session_dir: &Path, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Envelope> {
    let since = from.date_naive();
    let mut v: Vec<Envelope> =
        STREAMS.into_iter().flat_map(|s| crate::read::iter_since(session_dir, s, since)).filter(|e| e.ts >= from && e.ts <= to).collect();
    v.sort_by_key(|e| (e.ts, e.seq));
    v.dedup_by_key(|e| e.seq);
    v
}

/// The days from `from` to `to` that have no day file: `not_kept` when a retention pass ever ran in
/// the data dir (ADR 0018 D4 rule 3), else `gap`.
pub(crate) fn missing_days(session_dir: &Path, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<EvidenceNotSeen> {
    let have: BTreeSet<NaiveDate> = crate::list_stream_files(session_dir).unwrap_or_default().into_iter().map(|f| f.day).collect();
    let why = match session_dir.parent() {
        Some(d) if crate::retention::ran(d) => NotSeenWhy::NotKept,
        _ => NotSeenWhy::Gap,
    };
    let mut out = Vec::new();
    let mut day = from.date_naive();
    while day <= to.date_naive() {
        if !have.contains(&day) {
            let start = day.and_hms_opt(0, 0, 0).map_or(from, |t| t.and_utc()).max(from);
            let next = day.checked_add_days(Days::new(1)).unwrap_or(day);
            let end = next.and_hms_opt(0, 0, 0).map_or(to, |t| t.and_utc()).min(to);
            out.push(EvidenceNotSeen { source: "samples".into(), from: start, to: end, why });
        }
        match day.checked_add_days(Days::new(1)) {
            Some(d) => day = d,
            None => break,
        }
    }
    out
}

/// The time of the last sample or event line before `before` (crash recovery, ADR 0018 D4 rule 4).
pub(crate) fn last_line_before(session_dir: &Path, since: NaiveDate, before: DateTime<Utc>) -> Option<DateTime<Utc>> {
    [Stream::Samples, Stream::Events]
        .into_iter()
        .flat_map(|s| crate::read::iter_since(session_dir, s, since))
        .map(|e| e.ts)
        .filter(|t| *t < before)
        .max()
}

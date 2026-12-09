//! The analysis window of continuous mode (ADR 0013 D5): which calendar days the live analysis
//! reads, and where the kept data of a session starts (D4).

use crate::limits::{ANALYSIS_WINDOW_DAYS, ANALYSIS_WINDOW_SMALL_DAYS, SMALL_RAM_MAX_BYTES};
use crate::model::{Retention, SessionMeta, Stream};
use crate::store::{self, read};
use chrono::{DateTime, Days, NaiveDate, Utc};
use std::path::Path;

/// The days of the window when retention is on; `None` when it is off (no window, D5 rule 5).
/// `mem_total`: `MemTotal` of the host in bytes, `None` when it is not known (then 7 days).
/// A `max_age_days` below the window makes the window that short.
pub fn window_days(retention: &Retention, mem_total: Option<u64>) -> Option<u32> {
    if !retention.is_on() {
        return None;
    }
    let base = match mem_total {
        Some(m) if m < SMALL_RAM_MAX_BYTES => ANALYSIS_WINDOW_SMALL_DAYS,
        _ => ANALYSIS_WINDOW_DAYS,
    };
    Some(match retention.max_age_days {
        0 => base,
        age => base.min(age),
    })
}

/// The first day of a window of `days` calendar days that ends on `today` (UTC).
pub fn first_day(today: NaiveDate, days: u32) -> NaiveDate {
    today.checked_sub_days(Days::new(u64::from(days.max(1) - 1))).unwrap_or(NaiveDate::MIN)
}

/// Why the data of a report starts later than the session (D4 rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutBy {
    /// Older days are on disk, outside the analysis window.
    Window,
    /// Older days were deleted.
    Deleted,
}

/// The start of the kept data, when something before it is not read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cut {
    pub by: CutBy,
    /// The first sample or event line of the first day that is read.
    pub kept_from: DateTime<Utc>,
    /// The start of the session (`meta.json`), or the start of its oldest day file.
    pub session_start: DateTime<Utc>,
}

/// The cut of the session in `dir` when it is read from day `from_day` on (`None`: all days).
/// `None` when nothing is cut: no day before the first day read, and no day deleted after the
/// session started. A day counts as deleted only when retention ran in the data dir: with
/// retention off nothing is ever deleted, and every report stays as it was. Reads the file list
/// and the first line of two files.
pub(crate) fn cut(dir: &Path, from_day: Option<NaiveDate>, meta: Option<&SessionMeta>) -> Option<Cut> {
    let files = store::list_stream_files(dir).ok()?;
    let days = |st: Stream| files.iter().filter(move |f| f.stream == st).map(|f| f.day);
    let oldest = days(Stream::Samples).chain(days(Stream::Events)).min()?;
    let first_read = days(Stream::Samples).chain(days(Stream::Events)).filter(|d| from_day.is_none_or(|f| *d >= f)).min()?;
    let session_start = meta.map_or_else(|| oldest.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc(), |m| m.started);
    let by = if first_read > oldest {
        CutBy::Window
    } else if session_start.date_naive() < first_read && dir.parent().is_some_and(store::retention::ran) {
        CutBy::Deleted
    } else {
        return None;
    };
    let first_line = |st: Stream| read::iter_since(dir, st, first_read).next().map(|e| e.ts);
    let kept_from = first_line(Stream::Samples).into_iter().chain(first_line(Stream::Events)).min()?;
    Some(Cut { by, kept_from, session_start })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_3_days_below_the_small_ram_limit_7_when_unknown_and_none_with_retention_off() {
        let on = Retention { max_age_days: 30, ..Retention::default() };
        let budget = Retention { max_bytes: 1 << 30, ..Retention::default() };
        // (row, retention, MemTotal, window)
        let rows: [(&str, &Retention, Option<u64>, Option<u32>); 7] = [
            ("retention off: no window", &Retention::default(), Some(1 << 30), None),
            ("a 256 MB board (about 230 MB MemTotal)", &on, Some(230 * 1024 * 1024), Some(3)),
            ("one byte below the limit", &on, Some(SMALL_RAM_MAX_BYTES - 1), Some(3)),
            ("at the limit", &on, Some(SMALL_RAM_MAX_BYTES), Some(7)),
            ("MemTotal unknown", &on, None, Some(7)),
            ("a budget alone turns it on", &budget, None, Some(7)),
            ("max_age_days below the window", &Retention { max_age_days: 2, ..Retention::default() }, None, Some(2)),
        ];
        for (row, r, mem, want) in rows {
            assert_eq!(window_days(r, mem), want, "{row}");
        }
    }

    #[test]
    fn the_first_day_of_a_window_counts_today() {
        let d = |m: u32, day: u32| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        assert_eq!(first_day(d(3, 10), 7), d(3, 4));
        assert_eq!(first_day(d(3, 2), 3), d(2, 28));
        assert_eq!(first_day(d(3, 2), 1), d(3, 2));
    }
}

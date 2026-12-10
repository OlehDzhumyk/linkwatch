//! The parts of the time of one path (task 0470, docs/design/not-measured-time.md §2, §6.1):
//! measured, and the four reasons why the rest was not measured. They always add up to the span.

use super::super::limits::COVERAGE_NOTE_MIN_S;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The time of one path in whole seconds. Availability counts `measured_s` only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Coverage {
    /// The report time of the session: from the first to the end of the last tick.
    pub span_s: u64,
    /// Measured ticks (good or bad), observer ticks left out.
    pub measured_s: u64,
    /// Ticks without link or address (`classify::TickClass::NoLink`).
    pub no_link_s: u64,
    /// Ticks without a probe result (`classify::TickClass::NoResult`).
    pub no_result_s: u64,
    /// Ticks of measuring-host (observer) episodes.
    pub observer_s: u64,
    /// The rest: no sample of the path (monitor gaps, the service down, a clock step).
    pub no_data_s: u64,
}

/// The tick counts of one path that the parts come from.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::analyze) struct CoverageTicks {
    pub(in crate::analyze) measured: u64,
    pub(in crate::analyze) no_link: u64,
    pub(in crate::analyze) no_result: u64,
    pub(in crate::analyze) observer: u64,
}

/// The report span in seconds: from the first tick to the end of the last one (`tick_s` after its
/// start). 0 without data.
pub(in crate::analyze) fn span_s(from: Option<DateTime<Utc>>, to: Option<DateTime<Utc>>, tick_s: f64) -> f64 {
    match (from, to) {
        (Some(f), Some(t)) => (t - f).num_milliseconds() as f64 / 1000.0 + tick_s,
        _ => 0.0,
    }
}

impl Coverage {
    /// The parts of one path: each count times `tick_s`, rounded to whole seconds; no data is the
    /// rest of the span. With tick jitter the counted ticks can be longer than the span: then the
    /// span is their sum and no data is 0, so the parts still add up and no percent tops 100.
    pub(in crate::analyze) fn of(t: CoverageTicks, tick_s: f64, span_s: f64) -> Self {
        let secs = |n: u64| n as f64 * tick_s;
        Self::of_seconds(span_s, [secs(t.measured), secs(t.no_link), secs(t.no_result), secs(t.observer)])
    }

    /// The parts from seconds `[measured, no link, no result, observer]` and the span, each
    /// rounded to whole seconds, as [`Self::of`]. The run totals (`summary.json`) use it: a live run
    /// sums the length of its ticks and finds no observer time.
    pub fn of_seconds(span_s: f64, [measured, no_link, no_result, observer]: [f64; 4]) -> Self {
        let secs = |v: f64| v.max(0.0).round() as u64;
        let (measured_s, no_link_s, no_result_s, observer_s) = (secs(measured), secs(no_link), secs(no_result), secs(observer));
        let counted = measured_s + no_link_s + no_result_s + observer_s;
        let span_s = secs(span_s).max(counted);
        Self { span_s, measured_s, no_link_s, no_result_s, observer_s, no_data_s: span_s - counted }
    }

    /// Seconds that were not measured, for any reason.
    pub fn not_measured_s(&self) -> u64 {
        self.span_s.saturating_sub(self.measured_s)
    }

    /// The measured share in whole percent, rounded down: 99.6 % is 99, never 100 while time was
    /// not measured. A path without span is fully measured.
    pub fn measured_pct(&self) -> u64 {
        (self.measured_s * 100).checked_div(self.span_s).unwrap_or(100)
    }

    /// The not-measured time is long enough to show (`COVERAGE_NOTE_MIN_S`).
    pub fn needs_note(&self) -> bool {
        self.not_measured_s() >= COVERAGE_NOTE_MIN_S
    }

    /// The measured share that a surface shows next to the availability: only with a note
    /// ([`Self::needs_note`]).
    pub fn note_pct(&self) -> Option<u64> {
        self.needs_note().then(|| self.measured_pct())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(measured: u64, no_link: u64, no_result: u64, observer: u64) -> CoverageTicks {
        CoverageTicks { measured, no_link, no_result, observer }
    }

    #[test]
    fn the_parts_add_up_to_the_span_and_no_data_never_goes_below_zero() {
        let rows = [
            ("all measured", ticks(600, 0, 0, 0), 1.0, 600.0, (600, 0)),
            ("a gap is no data", ticks(500, 0, 0, 0), 1.0, 600.0, (600, 100)),
            ("jitter rounds the rest", ticks(1000, 0, 0, 0), 1.0, 1019.98, (1020, 20)),
            ("more ticks than span: the span grows", ticks(1000, 0, 0, 0), 1.0, 980.0, (1000, 0)),
            ("every part counts", ticks(10, 20, 30, 40), 2.0, 300.0, (300, 100)),
        ];
        for (name, t, tick_s, span, (want_span, want_no_data)) in rows {
            let c = Coverage::of(t, tick_s, span);
            assert_eq!((c.span_s, c.no_data_s), (want_span, want_no_data), "{name}");
            assert_eq!(c.measured_s + c.no_link_s + c.no_result_s + c.observer_s + c.no_data_s, c.span_s, "{name}");
        }
    }

    #[test]
    fn the_percent_rounds_down_and_the_note_starts_at_one_minute() {
        let c = |measured, span| Coverage { span_s: span, measured_s: measured, no_data_s: span - measured, ..Default::default() };
        assert_eq!(c(996, 1000).measured_pct(), 99, "99.6 % is never 100");
        assert_eq!(c(1000, 1000).measured_pct(), 100);
        assert_eq!(c(0, 0).measured_pct(), 100);
        assert_eq!(c(86_400, 100_800).measured_pct(), 85);
        assert!(!c(941, 1000).needs_note() && c(940, 1000).needs_note(), "59 s is noise, 60 s is a note");
        assert_eq!((c(941, 1000).note_pct(), c(940, 1000).note_pct()), (None, Some(94)));
    }
}

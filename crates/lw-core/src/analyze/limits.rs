//! Named thresholds of the analyzer (docs/ARCHITECTURE.md, P8), with the reason for each value.
//!
//! "Engineering estimate" means that no measurement backs the value yet. Such a value can
//! change when a labelled session shows it is wrong (docs/ARCHITECTURE.md §4.3). The thresholds
//! of the per-tick classifier are in `classify::limits`.

/// Smallest tick length we trust; guards against a zero or tiny `tick_s`. Engineering estimate.
const MIN_TICK_S: f64 = 0.2;

/// `tick_s`, or a sample interval that stands in for it, never below [`MIN_TICK_S`]: the one
/// place for this floor, so a zero or tiny length does not blow up a rate or a dose.
pub(crate) fn tick_floor(tick_s: f64) -> f64 {
    tick_s.max(MIN_TICK_S)
}

/// A path that was `Degraded` for at least this share (%) of its ticks gets a quality finding.
/// Engineering estimate: the classifier already needs 2 % loss or a slow median to say
/// `Degraded`; if that holds for one tick in twenty, a user feels it every day, while a few
/// stray windows stay below the line.
pub const DEGRADED_SHARE_PCT: f64 = 5.0;
/// A path that stayed `Degraded` for one unbroken run of at least this many seconds gets a
/// quality finding, even when the run is a small share of a long session.
/// Engineering estimate: five minutes is longer than a video call needs to fall apart and
/// longer than any single burst the 30 s classifier window can explain.
pub const DEGRADED_RUN_S: f64 = 300.0;
/// The share rule needs at least this many seconds of `Degraded` time in total.
/// Engineering estimate: a share of a very short session is noise (3 ticks of 50 are 6 %);
/// one minute is two classifier windows.
pub const DEGRADED_MIN_S: f64 = 60.0;

/// An outage that began during our own speed test counts as load-provoked only up to this length
/// (s); a longer one stays a network candidate. Engineering estimate. It is 15 s longer than the
/// 30 s that attribution gives a speed test (`SPEEDTEST_MAX_S` in `analyze::attribution::limits`).
/// The two rules answer different questions: attribution bounds how long a test can disturb the
/// path, this bound decides when an outage is too long to blame on our own load. No measurement
/// links the two values, so they stay different; making them equal is a behaviour change.
pub const LOAD_EPISODE_MAX_S: f64 = 45.0;

/// Two samples of a run further apart than this are not one interval of their byte deltas but a
/// forward clock step or a suspend: then the nominal tick is used. A late tick takes seconds, not
/// more. The limit is the larger of this and [`MAX_SAMPLE_INTERVAL_TICKS`] ticks.
pub const MAX_SAMPLE_INTERVAL_S: f64 = 10.0;
/// With a long tick (the Light profile: 5 s) one skipped tick is a little longer than
/// [`MAX_SAMPLE_INTERVAL_S`] (10.003 s); the nominal tick would then halve the time and double
/// the rate (review 8 S1). Two skipped ticks are three ticks plus the wake-up jitter of the
/// loop (milliseconds; the timer keeps its grid), so half a tick more is still one real interval.
pub const MAX_SAMPLE_INTERVAL_TICKS: f64 = 3.5;

/// A monitor restart gap longer than this (s) is a named monitor gap (see [`named_gap`]).
/// Engineering estimate: shorter gaps are a normal service restart.
pub const START_GAP_MIN_S: f64 = 5.0;

/// The length (s) of the monitor gap that `ev` ends, when the report names it in `monitor_gaps`:
/// a restart with `gap_s` above [`START_GAP_MIN_S`], or a host suspend. The one rule for the
/// notices, the `monitor_gap` blinds, the cut episodes (ADR 0011) and the session gaps.
pub fn named_gap(ev: &crate::model::EventKind) -> Option<f64> {
    use crate::model::EventKind;
    match ev {
        EventKind::Start { gap_s: Some(g), .. } if *g > START_GAP_MIN_S => Some(*g),
        EventKind::SuspendGap { secs } if *secs > 0.0 => Some(*secs),
        _ => None,
    }
}

/// A named monitor gap ends at most this far (s) from the first tick of a path after it: the
/// `start` event comes just before the first tick, a suspend event in the tick that sees the jump.
/// Engineering estimate: 5 ticks of 1 s, room for a slow first probe round and for a suspend
/// event that comes one tick late, and still short, so a path that is first seen later saw its
/// outage begin. Task 0337 found no real data for it: the one committed restart
/// (`upgrade-v0.13.0`) puts the first tick 0.12 s after the `start`, but its synthetic generator
/// sets that delay, and no golden session has a suspend.
pub(crate) const RUN_START_SLACK_S: i64 = 5;

/// A minute of channel busy time below this share (%) is never an anomaly, however quiet the channel
/// usually is (task 0198). Source: one vendor's voice guideline, "keep below 20 % for clear audio"
/// (Plasma Cloud, <https://support.plasma-cloud.com/hc/en-us/articles/12710618586141>); other
/// vendors' values not checked. It is not a measurement of ours.
pub const BUSY_ANOMALY_FLOOR_PCT: f64 = 20.0;

/// The Markdown anomaly list prints at most this many periods, the longest, so a long session stays readable.
pub const MARKDOWN_ANOMALY_LINES: usize = 100;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_keep_their_documented_relations() {
        // One run that meets the run rule also meets the minimum of the share rule.
        const { assert!(DEGRADED_RUN_S >= DEGRADED_MIN_S) };
        const { assert!(DEGRADED_SHARE_PCT > 0.0 && DEGRADED_SHARE_PCT < 100.0) };
    }

    #[test]
    fn tick_floor_raises_only_a_tiny_tick() {
        for (tick_s, want) in [(0.0, 0.2), (0.1, 0.2), (1.0, 1.0)] {
            assert_eq!(tick_floor(tick_s), want, "tick_s {tick_s}");
        }
    }
}

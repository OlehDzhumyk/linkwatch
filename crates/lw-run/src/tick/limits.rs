//! Thresholds of the tick loop, each with its reason.

/// An RTT above the probe timeout marks the tick `overrun` only when it is above the timeout by
/// this margin: the larger of [`RTT_OVER_TIMEOUT_MIN_MS`] and [`RTT_OVER_TIMEOUT_FRAC`] of the
/// timeout. Timers and the read of the answer can end a little after the timeout on a responsive
/// host (900.4 ms for 900 ms); a host stall adds hundreds of milliseconds.
pub(super) const RTT_OVER_TIMEOUT_MIN_MS: f64 = 50.0;
pub(super) const RTT_OVER_TIMEOUT_FRAC: f64 = 0.05;

/// A suspend (boot clock ahead of the monotonic clock) or a wall clock step is reported when the
/// clocks differ by more than this many seconds over one tick. NTP slews the wall clock by at most
/// 0.5 ms per second, so a larger difference is a step or a suspend; a smaller one is no event.
pub(super) const CLOCK_STEP_S: f64 = 2.0;

/// The onset goes to retention until this long after the outage ends (ADR 0013 D2 rule 4): the
/// incident bundle closes and is written then (task 0427: close plus 60 s).
pub(super) const OPEN_INCIDENT_AFTER: chrono::TimeDelta = chrono::TimeDelta::seconds(60);

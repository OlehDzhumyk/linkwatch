//! Thresholds of the tick loop, each with its reason.

/// A tick is `overrun` when it started later than this many periods after the previous tick
/// start, or when its probes ran longer than this many periods. The probe timeout is shorter than
/// one period, so a probe phase on a responsive host always ends within one period; half a period
/// more leaves room for scheduler jitter. A longer tick means the measuring host itself was
/// stalled (CPU, disk, swap, USB reset), and its RTTs and timeouts are no network evidence.
/// The config check keeps the timeout below the period (`lw-config` `config/validate.rs`,
/// `validate_inputs`). The full rule: `timing::TickClock::overrun`.
pub(super) const OVERRUN_PERIODS: f64 = 1.5;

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

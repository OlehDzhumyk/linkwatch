//! Thresholds of the tick loop, each with its reason.

/// A tick is `overrun` when it started later than this many periods after the previous tick
/// start, or when its probes ran longer than this many periods. The probe timeout is shorter than
/// one period, so a probe phase on a responsive host always ends within one period; half a period
/// more leaves room for scheduler jitter. A longer tick means the measuring host itself was
/// stalled (CPU, disk, swap, USB reset), and its RTTs and timeouts are no network evidence.
pub(super) const OVERRUN_PERIODS: f64 = 1.5;

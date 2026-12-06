//! The timing of one tick: suspend and clock-jump events, and the `overrun` flag.

use super::limits::OVERRUN_PERIODS;
use super::*;

type Wall = chrono::DateTime<chrono::Utc>;

/// The clocks at the start of the last tick: wall clock, monotonic and boot clock.
pub(super) struct TickClock {
    period: Duration,
    last: (Wall, u64, u64),
}

/// The time from the start of the last tick to this one, on each clock (seconds).
struct ClockStep {
    wall_d: f64,
    mono_d: f64,
    boot_d: f64,
    /// The tick started late: longer than the limit after the last tick start.
    late: bool,
}

impl TickClock {
    pub(super) fn new(period: Duration) -> Self {
        Self { period, last: (chrono::Utc::now(), mono_ns(), boot_ns()) }
    }

    /// Emits the suspend and clock-jump events of this tick. Returns whether the tick started late.
    pub(super) fn start(&mut self, ctx: &Ctx, tick: u64, at: Wall, start_mono: u64) -> bool {
        let d = self.step(tick, at, start_mono, boot_ns());
        if tick > 0 {
            if d.boot_d - d.mono_d > 2.0 {
                ctx.emit(EventKind::SuspendGap { secs: d.boot_d - d.mono_d });
            } else if (d.wall_d - d.mono_d).abs() > 2.0 {
                ctx.emit(EventKind::ClockJump { wall_delta_s: d.wall_d, mono_delta_s: d.mono_d });
            }
        }
        d.late
    }

    /// The `overrun` flag of a tick: it started late (`started_late`, from [`TickClock::start`]),
    /// or its probes ran from `start_mono` to `end_mono` (monotonic ns) longer than the limit. A
    /// host stall inside the probe phase so marks the stalled tick itself, not only the next one.
    pub(super) fn overrun(&self, started_late: bool, start_mono: u64, end_mono: u64) -> bool {
        started_late || self.longer_than_limit(end_mono.saturating_sub(start_mono) as f64 / 1e9)
    }

    fn longer_than_limit(&self, secs: f64) -> bool {
        secs > self.period.as_secs_f64() * OVERRUN_PERIODS
    }

    fn step(&mut self, tick: u64, at: Wall, start_mono: u64, boot: u64) -> ClockStep {
        let mono_d = start_mono.saturating_sub(self.last.1) as f64 / 1e9;
        let d = ClockStep {
            wall_d: (at - self.last.0).num_milliseconds() as f64 / 1000.0,
            mono_d,
            boot_d: boot.saturating_sub(self.last.2) as f64 / 1e9,
            late: tick > 0 && self.longer_than_limit(mono_d),
        };
        self.last = (at, start_mono, boot);
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000_000;

    /// One tick on fake clocks: start and end of the probes, in ms after the previous tick start.
    /// Returns the `overrun` flag of the tick.
    fn tick(c: &mut TickClock, n: u64, start_ms: u64, end_ms: u64) -> bool {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let start = 10 * S + start_ms * 1_000_000;
        let d = c.step(n, t0 + chrono::Duration::milliseconds(start_ms as i64), start, start);
        c.overrun(d.late, start, 10 * S + end_ms * 1_000_000)
    }

    /// Task 0285, synthetic case: period 1 s; the host is frozen from 0.3 s to 2.8 s of tick N.
    #[test]
    fn a_host_stall_marks_the_stalled_tick_and_the_late_next_tick() {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut c = TickClock { period: Duration::from_millis(1000), last: (t0, 10 * S, 10 * S) };
        let flags = [
            tick(&mut c, 1, 1000, 1050),
            tick(&mut c, 2, 2000, 4800),
            tick(&mut c, 3, 5000, 5050),
            tick(&mut c, 4, 6000, 6050),
        ];
        assert_eq!(flags, [false, true, true, false], "tick N ran 2.8 s; tick N+1 started 3 s after N");
    }

    #[test]
    fn a_tick_at_the_limit_is_not_overrun() {
        let c = TickClock { period: Duration::from_millis(1000), last: (chrono::Utc::now(), 0, 0) };
        assert!(!c.overrun(false, 5 * S, 5 * S + 1_500_000_000), "1.5 s is the limit");
        assert!(c.overrun(false, 5 * S, 5 * S + 1_501_000_000));
        assert!(c.overrun(true, 5 * S, 5 * S + 10), "a late start stays overrun");
    }
}

//! The time of one poll of the router, and of each request in it (task 0824).
//!
//! The router counts on while the host sleeps, so a rate needs a clock that counts the sleep, and one that
//! no time service and no person sets: not the wall clock. `lw_clock::boot_ns` is that clock on each system:
//! `CLOCK_BOOTTIME` on Linux, `CLOCK_MONOTONIC` on macOS (it runs in a sleep there) and the performance
//! counter on Windows. `Instant` stops in a sleep on Linux and macOS: the difference is the sleep. On Windows
//! `Instant` counts it too: a sleep in a request shows there only as a long answer (`ANSWER_SHARE_MAX`).

use super::limits::SLEEP_MIN;
use std::time::{Duration, Instant};

/// One moment on two clocks, each from any fixed start.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Now {
    /// Counts the sleep of the host, and never jumps.
    pub(crate) real: Duration,
    /// Stops while the host sleeps, if the system has such an `Instant`.
    pub(crate) awake: Duration,
}

impl Now {
    /// This moment; `started` is the zero of `awake`.
    pub(crate) fn read(started: Instant) -> Self {
        Self { real: Duration::from_nanos(lw_clock::boot_ns()), awake: started.elapsed() }
    }

    /// The host slept between `before` and this moment.
    pub(crate) fn slept_since(self, before: Self) -> bool {
        self.real.saturating_sub(before.real).saturating_sub(self.awake.saturating_sub(before.awake)) > SLEEP_MIN
    }
}

/// The start and the end of one poll, or of one request. The router read its totals somewhere between them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PollTime {
    pub(crate) start: Now,
    pub(crate) end: Now,
}

impl PollTime {
    /// The host slept between them: nobody knows if a total is from before the sleep or from after it.
    pub(crate) fn has_sleep(&self) -> bool {
        self.end.slept_since(self.start)
    }

    /// The real time between them.
    pub(crate) fn length(&self) -> Duration {
        self.end.real.saturating_sub(self.start.real)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 0824, f3: `real` is the boot clock and `awake` is the time since the start.
    #[test]
    fn a_moment_has_the_boot_clock_and_the_time_since_the_start() {
        let started = Instant::now();
        std::thread::sleep(Duration::from_millis(2));
        let first = lw_clock::boot_ns();
        let now = Now::read(started);
        let (last, elapsed) = (lw_clock::boot_ns(), started.elapsed());
        assert!((first..=last).contains(&(now.real.as_nanos() as u64)), "{first} {now:?} {last}");
        assert!((Duration::from_millis(2)..=elapsed).contains(&now.awake), "{now:?} {elapsed:?}");
    }
}

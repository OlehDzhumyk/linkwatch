//! The time of a tick on two clocks (task 0827): the wall clock names the moment, the boot clock
//! measures how long something lasted. The core reads neither: the caller gives both.

use chrono::{DateTime, Utc};
use std::time::Duration;

/// The time of one tick. A replay of stored lines knows the wall time only (`From<DateTime<Utc>>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// The wall clock: the time service or a person can move it.
    pub at: DateTime<Utc>,
    /// The boot clock of this host: it counts the sleep, and nobody moves it. `None`: not read.
    pub boot: Option<Duration>,
}

impl Moment {
    /// A live moment. `boot_ns`: the boot clock in ns; 0 is a failed read (`lw_clock::boot_ns`).
    pub fn live(at: DateTime<Utc>, boot_ns: u64) -> Self {
        Self { at, boot: (boot_ns > 0).then(|| Duration::from_nanos(boot_ns)) }
    }

    /// Seconds from `start` to this moment, in whole milliseconds. By the boot clock, so a sleep
    /// counts and a step of the wall clock does not. Without a boot time on both sides it is the
    /// difference of the wall clock.
    pub fn since(self, start: Self) -> f64 {
        let boot = self.boot.zip(start.boot).and_then(|(now, start)| now.checked_sub(start));
        let ms = boot.map_or_else(|| (self.at - start.at).num_milliseconds() as f64, |d| d.as_millis() as f64);
        ms / 1000.0
    }
}

impl From<DateTime<Utc>> for Moment {
    fn from(at: DateTime<Utc>) -> Self {
        Self { at, boot: None }
    }
}

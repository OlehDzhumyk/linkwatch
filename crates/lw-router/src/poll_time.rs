//! The time of one poll of the router (task 0824).

use std::time::Duration;

/// One moment on two clocks, each from any fixed start.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Now {
    /// Counts the sleep of the host too: the router counts on in that time.
    pub(crate) real: Duration,
    /// Stops while the host sleeps (Linux, macOS).
    pub(crate) awake: Duration,
}

/// The start and the end of one poll. The router gave its totals somewhere between them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PollTime {
    pub(crate) start: Now,
    pub(crate) end: Now,
}

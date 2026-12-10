//! The count of wrong tokens per peer (release security review should 1): after
//! [`WRONG_TOKEN_MAX`] wrong tokens in [`WRONG_TOKEN_WINDOW_S`] a peer waits until its window ends.
//! The count is per peer only, so a stranger can never lock the owner out of another device.

use crate::limits::{WRONG_TOKEN_MAX, WRONG_TOKEN_PEERS, WRONG_TOKEN_WINDOW_S};
use std::net::IpAddr;
use std::time::Duration;

/// The wrong-token counts of the server. Memory only.
#[cfg_attr(not(test), expect(dead_code, reason = "red step of task 0493"))]
pub(crate) struct TokenGuard {
    epoch: std::time::Instant,
}

#[cfg_attr(not(test), expect(dead_code, reason = "red step of task 0493"))]
impl TokenGuard {
    pub(crate) fn new() -> Self {
        let _ = (WRONG_TOKEN_MAX, WRONG_TOKEN_PEERS, WRONG_TOKEN_WINDOW_S);
        Self { epoch: std::time::Instant::now() }
    }

    /// The time since the server start: the clock of the windows.
    pub(crate) fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    /// Seconds until `ip` may give a token again; None when it may now.
    pub(crate) fn wait_at(&self, _ip: IpAddr, _now: Duration) -> Option<u64> {
        None
    }

    /// Counts one wrong token `value` of `ip`. The same value as the last wrong one of this peer
    /// (an old cookie, a reload) is not counted again. True when this try reached the limit: the
    /// one moment of the window to write the log line.
    pub(crate) fn wrong_at(&self, _ip: IpAddr, _value: &[u8], _now: Duration) -> bool {
        false
    }

    /// The number of peers in the table.
    pub(crate) fn peers(&self) -> usize {
        0
    }
}

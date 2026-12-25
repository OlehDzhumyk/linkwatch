//! The rate bound of the manager events: what one source can store, and ask for, in one window.

use super::*;

/// The events of one source that share a window, the places in it, the name lookups and the kept names.
pub(super) type Who = (ManagerSource, Share);

/// `connect_status` is apart, so that it changes nothing for the other events: a disconnect is stored in the same cases
/// with and without status codes before it (task 0677).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Share {
    Codes,
    Connect,
}

impl Share {
    pub(super) fn of(change: ManagerChange) -> Self {
        if change == ManagerChange::ConnectStatus { Self::Connect } else { Self::Codes }
    }
    /// The events that one window stores.
    pub(super) fn bound(self) -> u32 {
        match self {
            Self::Codes => limits::PER_WINDOW,
            Self::Connect => limits::CONNECT_PER_WINDOW,
        }
    }
    /// Whose kept names these events use: a status code can use the name of a disconnect, not the other way.
    pub(super) fn names(self) -> &'static [Self] {
        match self {
            Self::Codes => &[Self::Codes],
            Self::Connect => &[Self::Codes, Self::Connect],
        }
    }
}

/// The events of one share of a source in the window that started at `start`.
///
/// Not `lw_sense::budget` (task 0752): that one gives back one event each period, this one gives
/// back all `PER_WINDOW` when the window of 10 minutes ends, so a flip loop would store other
/// events. The window is also the one of the name lookups, and `lost` counts signals that never
/// asked for a place (`State::lose`).
pub(super) struct Rate {
    start: tokio::time::Instant,
    pub(super) stored: u32,
    pub(super) lost: u64,
    /// Name lookups that failed since the last one that worked.
    pub(super) failed_lookups: u32,
    /// The time that the reader waited for name lookups.
    pub(super) lookup_time: Duration,
}

impl Rate {
    pub(super) fn new(now: tokio::time::Instant) -> Self {
        Self { start: now, stored: 0, lost: 0, failed_lookups: 0, lookup_time: Duration::ZERO }
    }
    /// Starts a new window when the old one ended; returns its lost count when it is not 0.
    pub(super) fn roll(&mut self, now: tokio::time::Instant) -> Option<u64> {
        if now.duration_since(self.start) < limits::WINDOW {
            return None;
        }
        let lost = std::mem::take(&mut self.lost);
        *self = Self::new(now);
        (lost > 0).then_some(lost)
    }
    /// Counts one event: true when it is under the bound.
    pub(super) fn take(&mut self, bound: u32) -> bool {
        self.stored += 1;
        let free = self.stored <= bound;
        self.lost += u64::from(!free);
        free
    }
}

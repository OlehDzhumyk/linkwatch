//! The journal lines of the run (task 0542): what a person reads in `journalctl -u linkwatch`.
//!
//! Rules: one line for a state change, never one line per poll; no address, MAC or SSID in a line
//! at INFO or above (the repository and bug reports are public; addresses go to DEBUG).

#[cfg(test)]
pub(crate) mod capture;
mod events;
pub mod panic;
mod repeats;
#[cfg(test)]
mod tests;

pub(crate) use events::event_line;
pub(crate) use repeats::Repeats;

/// The part of a session id that is safe in a journal line: its time stamp. The id goes on with
/// `_<point>` (task 0546), and a point or label names a place in the home.
pub(crate) fn stamp(session_id: &str) -> &str {
    session_id.split('_').next().unwrap_or(session_id)
}

pub(crate) mod limits {
    /// A failure that goes on logs a count again after this many failed polls (one poll per
    /// second in `deep` mode: once per hour). Between the first line and this count: silence.
    pub(crate) const REPEAT_COUNT_EVERY: u64 = 3600;

    /// A (read, path) that no poll touched for this long is gone: the interface was removed. The
    /// poll interval can be up to 86400 s (`wifi_s`, `survey_s`): such an interface is dropped
    /// between two polls and its "works again" line is lost (task 0552). A shorter interval is safe.
    pub(crate) const REPEAT_IDLE: std::time::Duration = std::time::Duration::from_secs(30 * 60);
}

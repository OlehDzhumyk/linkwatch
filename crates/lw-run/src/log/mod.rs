//! The journal lines of the run (task 0542): what a person reads in `journalctl -u linkwatch`.
//!
//! Rules: one line for a state change, never one line per poll; no address, MAC or SSID in a line
//! at INFO or above (the repository and bug reports are public; addresses go to DEBUG). An interface
//! name can hold a MAC (`wlx<12 hex digits>`): a line has its alias (`lw_model::iface_alias`), and an
//! error text goes through [`error_text`] (task 0556).

#[cfg(test)]
pub(crate) mod capture;
mod events;
#[cfg(test)]
mod iface_tests;
pub mod panic;
mod repeats;
#[cfg(test)]
mod tests;

pub(crate) use events::event_line;
pub(crate) use repeats::Repeats;

/// `err` with its causes for a journal line: an interface name made from a MAC is its alias.
pub(crate) fn error_text(err: &anyhow::Error) -> String {
    crate::model::alias_mac_names(&format!("{err:#}")).into_owned()
}

pub(crate) mod limits {
    /// A failure that goes on logs a count again after this many failed polls (one poll per
    /// second in `deep` mode: once per hour). Between the first line and this count: silence.
    pub(crate) const REPEAT_COUNT_EVERY: u64 = 3600;
}

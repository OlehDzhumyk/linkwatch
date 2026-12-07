//! The modes of the live hold ([`super::OverrunHold`]) and its stall mark. The transition table:
//! `tasks/0365-overrun-hold-explicit-modes.md`.

/// The stall mark: the shown verdict can come from a host stall, and not enough ticks on time came
/// since. [`Mode::Pinned`] holds the mark itself, so a pin without the mark cannot be built.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct StallMark(());

impl StallMark {
    pub(super) const fn set() -> Self {
        Self(())
    }
}

/// The mode of the hold: exactly one at a time, so "confirmed and settling" cannot be built.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// No window, no confirmed outage, no pin.
    Idle,
    /// A held late tick came, and the window did not end since (task 0333). `held`: the ticks
    /// held since the window began, at least 1. `evidence`: the evidence ticks of a failing held
    /// layer in the window, not in a row; `late`: the late ticks of the window (task 0363).
    Settling { held: u32, evidence: u32, late: u32 },
    /// The failing verdict that shows was confirmed on time: `debounce` evidence ticks in a row.
    Confirmed(Weak),
    /// A failing held layer shows with the stall mark and stays (task 0343 rule 28, R20), until
    /// `debounce` evidence ticks confirm a layer, `AllOk` comes or the mark clears.
    Pinned(StallMark),
}

/// The weak ticks of a confirmed outage, for its cap (task 0343 rules 23, 27).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Weak {
    /// The ticks since the last run of `debounce` evidence ticks (late ticks and ticks on time
    /// with fewer evidence ticks in a row).
    pub(super) in_row: u32,
    /// A late tick came since the last run: only then the weak cap counts (review 0343 r2 Opus
    /// f1; own ticks alone hold a confirmed outage, D4).
    pub(super) late_since_run: bool,
}

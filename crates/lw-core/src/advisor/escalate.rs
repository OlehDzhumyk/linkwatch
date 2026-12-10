//! The escalation rule (task 0432, docs/ADVISOR.md "After incidents", design
//! docs/design/EVIDENCE-AND-CANARY.md §7.3): "start simple; if the problem stays, raise the level".
//!
//! When at least [`limits::MIN_INCIDENTS`] incidents in [`limits::WINDOW_DAYS`] days end
//! `inconclusive` with the same blind, and a step removes that blind, the rule gives one step: a free
//! physical step first (a cable path, power save off), then the level `diagnose`, then `deep`,
//! then a second point or a pack for the router admin. It reads the blinds only: it names no
//! cause and changes no verdict. `check`, the web and the run call this one function.

use crate::analyze::attribution::{Attribution, BlindCause};
use chrono::{DateTime, Utc};
use lw_model::EvidenceLevel;

pub mod limits {
    /// Incidents with the same blind before the advisor speaks (design §7.3 proposal): one or two
    /// blinded incidents can be chance; three in a week are a pattern worth a step.
    pub const MIN_INCIDENTS: usize = 3;
    /// The window of the count: a week holds each weekday (an evening fault of one day too).
    pub const WINDOW_DAYS: i64 = 7;
}

/// The codes this rule adds to the advisor (the physical steps keep their `check` codes).
pub const CODES: [&str; 2] = ["escalate_diagnose", "escalate_deep"];

/// One step of the ladder, in ladder order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// Add a monitored Ethernet path (free, physical; code `no_wired_path`).
    CablePath,
    /// Turn Wi-Fi power save off (free, physical; code `wifi_power_save`).
    PowerSaveOff,
    /// Raise the evidence level to `diagnose` (the journal reader).
    Diagnose,
    /// Raise the evidence level to `deep` for a limited time.
    Deep,
    /// `deep` is in force and the blind stays: a second measuring point, or the pack for the router admin.
    SendPack,
}

impl Step {
    /// The advisor code of the step. `SendPack` is the step after `deep`: it keeps that code, so one
    /// `[advisor] accept` silences both.
    pub const fn code(self) -> &'static str {
        match self {
            Step::CablePath => "no_wired_path",
            Step::PowerSaveOff => "wifi_power_save",
            Step::Diagnose => CODES[0],
            Step::Deep | Step::SendPack => CODES[1],
        }
    }
}

/// One past incident, as the report or the evidence index stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct PastIncident {
    pub start: DateTime<Utc>,
    pub attribution: Attribution,
    pub blinds: Vec<BlindCause>,
}

/// What the host has now: the paths and the evidence level in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ladder {
    /// A Wi-Fi path is monitored.
    pub wifi_path: bool,
    /// An Ethernet path is monitored (the cable path).
    pub wired_path: bool,
    pub level: EvidenceLevel,
}

/// The one suggestion, with its evidence: the blind and the incidents it hid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Escalation {
    pub step: Step,
    pub blind: BlindCause,
    /// The starts of the counted incidents, oldest first.
    pub incidents: Vec<DateTime<Utc>>,
}

/// The steps that remove a blind, in ladder order. Empty: no step of the ladder removes it (its
/// own `check` item tells the fix, for example `clock_unsynced`).
pub fn removed_by(_blind: BlindCause) -> &'static [Step] {
    &[]
}

/// The one step to suggest at `now`, or None. `accepted`: the codes of `[advisor] accept`.
pub fn escalate(_incidents: &[PastIncident], _ladder: &Ladder, _accepted: &[String], _now: DateTime<Utc>) -> Option<Escalation> {
    None
}

#[cfg(test)]
#[path = "escalate_tests.rs"]
mod tests;

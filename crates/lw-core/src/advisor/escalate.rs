//! The escalation rule (task 0432, docs/ADVISOR.md "After incidents", design
//! docs/design/EVIDENCE-AND-CANARY.md §7.3): "start simple; if the problem stays, raise the level".
//!
//! When at least [`limits::MIN_INCIDENTS`] incidents in [`limits::WINDOW_DAYS`] days end
//! `inconclusive` with the same blind, and a step removes that blind, the rule gives one step: a free
//! physical step first (a cable path, power save off), then the level `diagnose`, then `deep`,
//! then a second point or a pack for the router admin. It reads the blinds only: it names no
//! cause and changes no verdict. `check`, the web and the run call this one function.

use crate::analyze::attribution::{Attribution, BlindCause};
use chrono::{DateTime, TimeDelta, Utc};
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

/// One step of the ladder, in ladder order. The web API names it in snake_case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "EscalateStep"))]
#[serde(rename_all = "snake_case")]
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
/// own `check` item tells the fix, for example `clock_unsynced`). A busy or weak radio blinds only
/// a Wi-Fi drop with no independent path (`attribution/blinding.rs`): a cable path is that path;
/// the journal (`diagnose`) gives the AP disconnect reasons; `deep` traces beyond the router.
pub fn removed_by(blind: BlindCause) -> &'static [Step] {
    match blind {
        BlindCause::BusyChannel | BlindCause::WeakSignal => &[Step::CablePath, Step::Diagnose, Step::Deep],
        BlindCause::PowerSave => &[Step::PowerSaveOff],
        // The kernel facts of the journal show what the host itself did (playbook P9).
        BlindCause::ObserverPolluted => &[Step::Diagnose],
        // The trace of `deep` finds the hop that separates the line from the internet.
        BlindCause::IspHopUnknown => &[Step::Deep],
        BlindCause::ClockUnsynced | BlindCause::Vpn | BlindCause::MonitorGap | BlindCause::SelfTraffic | BlindCause::OwnSpeedTests => &[],
        // No step makes a router answer ICMP.
        BlindCause::GatewaySilent => &[],
    }
}

/// True when the step is still to do on this host: not done, it applies, and not accepted.
fn open(step: Step, ladder: &Ladder, accepted: &[String]) -> bool {
    let to_do = match step {
        Step::CablePath => ladder.wifi_path && !ladder.wired_path,
        Step::PowerSaveOff => ladder.wifi_path,
        Step::Diagnose => ladder.level == EvidenceLevel::Basic,
        Step::Deep => ladder.level != EvidenceLevel::Deep,
        Step::SendPack => ladder.level == EvidenceLevel::Deep,
    };
    to_do && !accepted.iter().any(|a| a == step.code())
}

/// The first open step for a blind: its own steps in ladder order, then the pack after `deep`.
fn next_step(blind: BlindCause, ladder: &Ladder, accepted: &[String]) -> Option<Step> {
    let steps = removed_by(blind);
    if steps.is_empty() {
        return None;
    }
    steps.iter().copied().chain([Step::SendPack]).find(|s| open(*s, ladder, accepted))
}

/// The starts of the `inconclusive` incidents in the window that carry `blind`, oldest first,
/// each once.
fn hidden_by(blind: BlindCause, incidents: &[PastIncident], now: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let from = now - TimeDelta::days(limits::WINDOW_DAYS);
    let mut starts: Vec<DateTime<Utc>> = incidents
        .iter()
        .filter(|i| i.attribution == Attribution::Inconclusive && i.start > from && i.start <= now && i.blinds.contains(&blind))
        .map(|i| i.start)
        .collect();
    starts.sort_unstable();
    starts.dedup();
    starts
}

/// Every blind, in a fixed order (the tie order of [`escalate`]).
const BLINDS: [BlindCause; 11] = [
    BlindCause::BusyChannel,
    BlindCause::WeakSignal,
    BlindCause::PowerSave,
    BlindCause::ObserverPolluted,
    BlindCause::IspHopUnknown,
    BlindCause::ClockUnsynced,
    BlindCause::Vpn,
    BlindCause::MonitorGap,
    BlindCause::SelfTraffic,
    BlindCause::OwnSpeedTests,
    BlindCause::GatewaySilent,
];

/// The one step to suggest at `now`, or None. `accepted`: the codes of `[advisor] accept`. When
/// two blinds count, the one with more incidents wins; on a tie, the lower step, then [`BLINDS`].
pub fn escalate(incidents: &[PastIncident], ladder: &Ladder, accepted: &[String], now: DateTime<Utc>) -> Option<Escalation> {
    BLINDS
        .iter()
        .filter_map(|&blind| {
            let hidden = hidden_by(blind, incidents, now);
            let step = next_step(blind, ladder, accepted)?;
            (hidden.len() >= limits::MIN_INCIDENTS).then_some(Escalation { step, blind, incidents: hidden })
        })
        .min_by_key(|e| (std::cmp::Reverse(e.incidents.len()), e.step))
}

#[cfg(test)]
#[path = "escalate_tests.rs"]
mod tests;

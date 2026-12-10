//! The escalation item of the web (task 0432, docs/ADVISOR.md phase 3): `LevelResponse.escalation`.
//! The rule and its input are in lw-run (`escalate_input::advice_of_session`), which `check` and
//! the run call too; this file gives the item its API shape. The UI gives it words (EN, UK).

use chrono::{DateTime, Utc};
use lw_core::advisor::escalate::Step;
use lw_core::analyze::attribution::BlindCause;
use lw_run::escalate_input::{advice_of_session, limits};
use serde::Serialize;
use std::path::Path;

/// One suggestion after blinded incidents: the step, its code, and the evidence.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct EscalationView {
    /// The advisor code (`[advisor] accept` silences it).
    pub code: String,
    pub step: Step,
    /// The blind that hid the incidents.
    pub blind: BlindCause,
    /// The start of each counted incident, oldest first.
    pub incidents: Vec<DateTime<Utc>>,
    /// The window of the count in days.
    pub days: u32,
}

/// The item of the running session (its config as `meta.json` stores it) at `now`, or None.
pub(crate) fn item(config: Option<&serde_json::Value>, data_dir: &Path, now: DateTime<Utc>) -> Option<EscalationView> {
    let e = advice_of_session(config?, data_dir, now)?;
    Some(EscalationView {
        code: e.step.code().to_owned(),
        step: e.step,
        blind: e.blind,
        incidents: e.incidents,
        days: u32::try_from(limits::WINDOW_DAYS).unwrap_or_default(),
    })
}

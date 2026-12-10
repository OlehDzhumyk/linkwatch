//! The readiness level that the run records at its start (task 0435, docs/design/canary-mark-and-stats.md).

use serde::{Deserialize, Serialize};

/// The readiness verdict of the preflight check (`lw-check`: `ReadyLevel`) at the start of a run.
/// The canary health mark reads it ([`EventKind::Readiness`](super::EventKind::Readiness)).
/// The JSON strings are stored in sessions: they only grow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum StartReadiness {
    /// Nothing found that spoils a conclusion.
    Go,
    /// The run works, some conclusions are weaker.
    GoWithCaveats,
    /// A blocking item: the run started although the check said no.
    NoGo,
    /// A level that this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

//! The incident evidence bundle (ADR 0018): a redacted copy of the stored lines around an incident,
//! written by the store, never in the tick loop.

use crate::model::{EvidenceKind, EvidenceLive};
use chrono::{DateTime, Utc};
use std::io;
use std::path::Path;

/// One trigger from the run (ADR 0018 D2 rule 1): `(kind, onset, end, paths, network_caused)`, and
/// the live verdict and health mark at the end for the `live` section.
#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub kind: EvidenceKind,
    pub onset: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// The interfaces with a bad state in the outage; empty for a mark.
    pub paths: Vec<String>,
    pub network_caused: Option<bool>,
    pub live: Option<EvidenceLive>,
}

/// Takes one trigger in the session dir `dir`: a `pending` entry, the bundle, then the entry state.
pub(crate) fn process(_dir: &Path, _t: &Trigger, _now: DateTime<Utc>, _disk_mode: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod redact_tests;

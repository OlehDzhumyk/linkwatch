//! `meta.json`: what a session says about itself.

use super::{NetworkFingerprint, PathTarget};
use crate::{AdapterId, Signal, SignalMissing, SignalSet};
use serde::{Deserialize, Serialize};

/// Session metadata written once to meta.json of a session directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionMeta {
    pub v: u32,
    pub session: String,
    pub started: chrono::DateTime<chrono::Utc>,
    pub host: String,
    pub version: String,
    /// Observation point id from the site file, e.g. "B1/F2/R3". Optional.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Free-text note about the measurement (window open, furniture moved). Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub config: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz_offset_s: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_synced: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkFingerprint>,
    /// The network of each path at session start (task 0442). Sessions before it have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<PathTarget>,
    /// The signals that the platform gives (ADR 0024). None: the full Linux set. A later
    /// `EventKind::Signals` replaces it from its own time on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signals: Option<SignalSet>,
    /// The adapter of each path (task 0662): one entry for a path from each run (task 0698), and one
    /// more when a later read of the run gave other values. Ask [`SessionMeta::adapter_at`]: an empty list is "not known".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adapters: Vec<AdapterId>,
}

impl SessionMeta {
    /// The adapter that measured the path `iface` at the time `at`. `None`: **not known** (a session
    /// before task 0662, the time before its first read, a system without this read). Two sessions
    /// that both give `None` are not "the same adapter": never compare the two options with `==`.
    ///
    /// An entry has no end: it holds until the next one of the path, also while the adapter is away
    /// and over a restart. The entry of another adapter can come 10 s after the change, later when the
    /// driver does not answer; until then this gives the adapter before it. Each run confirms each
    /// path once: a `since` before the start of the run of `at` means "not confirmed in this run".
    pub fn adapter_at(&self, iface: &str, at: chrono::DateTime<chrono::Utc>) -> Option<&AdapterId> {
        self.adapters.iter().rev().find(|a| a.iface == iface && a.since <= at)
    }

    /// Why `signal` is missing at the start of the session; `None`: the platform gives it. A session
    /// with no set (Linux, and each session before ADR 0024) gives every signal.
    pub fn missing_signal(&self, signal: Signal) -> Option<SignalMissing> {
        self.signals.as_ref().and_then(|set| set.why_missing(signal))
    }
}

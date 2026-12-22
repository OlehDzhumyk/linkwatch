//! `meta.json`: what a session says about itself.

use super::{NetworkFingerprint, PathTarget};
use crate::{Signal, SignalMissing, SignalSet};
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
}

impl SessionMeta {
    /// Why `signal` is missing at the start of the session; `None`: the platform gives it. A session
    /// with no set (Linux, and each session before ADR 0024) gives every signal.
    pub fn missing_signal(&self, signal: Signal) -> Option<SignalMissing> {
        self.signals.as_ref().and_then(|set| set.why_missing(signal))
    }
}

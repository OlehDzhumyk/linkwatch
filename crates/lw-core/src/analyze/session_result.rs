//! What one loaded session gives, as a plain value. `session::load` (a service) fills it from a
//! session folder; `compare` and the surfaces only read it, so the core needs no loader.

use super::Report;
use crate::model::{NetworkFingerprint, SessionMeta};
use chrono::{DateTime, Utc};

/// What one session folder gives: its identity, the network fingerprint, the clock facts, the
/// time ranges with no data, and the analyzer [`Report`].
#[derive(Debug, Clone)]
pub struct SessionResult {
    pub id: String,
    pub label: String,
    pub meta: Option<SessionMeta>,
    pub network: NetworkFingerprint,
    pub clock_synced: Option<bool>,
    pub clock_jumps: usize,
    pub gaps: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    pub report: Report,
}

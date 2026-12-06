//! The result of one active probe: the type that every probe answer of a [`super::Sample`] has.

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// Result of one active probe (ICMP echo, TCP connect, DNS query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ProbeResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<f64>,
    /// Short machine-readable error code: "timeout", "unreachable",
    /// "no_route", "bind_failed", "late_reply", "send_failed", "refused", ...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<String>,
    /// The server asked, for a DNS query only. All paths ask the same one in a tick; sessions
    /// before task 0303 have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Ipv4Addr>,
}

impl ProbeResult {
    pub fn ok(rtt_ms: f64) -> Self {
        Self { ok: true, rtt_ms: Some(rtt_ms), err: None, server: None }
    }
    pub fn fail(err: impl Into<String>) -> Self {
        Self { ok: false, rtt_ms: None, err: Some(err.into()), server: None }
    }
    /// This result, asked of the DNS server `server`.
    #[must_use]
    pub fn from_server(self, server: Ipv4Addr) -> Self {
        Self { server: Some(server), ..self }
    }
}

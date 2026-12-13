//! The per-hop ICMP trace and the Path MTU probe of a path at level `deep` (task 0226,
//! docs/design/path-trace.md §5): the payloads of `EventKind::PathTrace` and `EventKind::Pmtu`.
//! Collection only: no rule reads them before 1.0, and the PMTU event holds no decision.
//! The JSON strings are stored in sessions: they only grow. Every enum has an `other` value for a
//! value of a newer version.

use super::PathState;
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// Why a trace ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceTrigger {
    /// The path failed beyond the router for 3 ticks (spec §2.2).
    Incident,
    /// The hourly trace of a healthy path: the normal route (spec §2.4).
    Baseline,
    #[serde(other)]
    Other,
}

/// How a trace ended (spec §3 item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceStop {
    /// The target answered with an echo reply.
    Reached,
    /// The last TTL was done.
    MaxHops,
    /// 4 hops in a row had no answer.
    Silent,
    /// A socket error.
    Error,
    /// The run stopped, or `deep` ended.
    Cancelled,
    /// The time limit of one trace passed.
    Timeout,
    #[serde(other)]
    Other,
}

/// Who answered at one TTL, decided at record time (spec §5.3). The address is kept only for
/// `isp_hop` and `public`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HopClass {
    Gateway,
    Lan,
    IspHop,
    Cgnat,
    Private,
    Public,
    /// No probe of this TTL got an answer.
    None,
    #[serde(other)]
    Other,
}

impl HopClass {
    /// The session keeps the address of this class (spec §5.3 rules 1 and 2).
    pub fn keeps_addr(self) -> bool {
        matches!(self, HopClass::IspHop | HopClass::Public)
    }
}

/// The ICMP type of the answers of one TTL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HopAnswer {
    TimeExceeded,
    EchoReply,
    Unreachable,
    #[serde(other)]
    Other,
}

/// One TTL of a trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceHop {
    pub ttl: u8,
    pub class: HopClass,
    /// Only for class `isp_hop` and `public`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<Ipv4Addr>,
    pub sent: u8,
    pub answered: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<HopAnswer>,
    /// Median RTT of the answers, 0.1 ms steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtt_ms: Option<f64>,
    /// The answers came from more than one address (load balancing); class and address are of the first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other: bool,
}

/// One trace of a path towards its first internet target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathTrace {
    pub iface: String,
    pub trigger: TraceTrigger,
    /// The first bad tick of the outage (`incident` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onset: Option<chrono::DateTime<chrono::Utc>>,
    /// The instant state at the trigger (`incident` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<PathState>,
    /// The configured internet target (public, from the config).
    pub target: Ipv4Addr,
    pub stop: TraceStop,
    /// From the first send to the end, by the monotonic clock.
    pub duration_ms: u64,
    /// One row per TTL that was sent, in TTL order (at most 12).
    #[serde(default)]
    pub hops: Vec<TraceHop>,
    /// The socket error that ended the trace (`permission`, `send_failed`, ...; review 0483 r1
    /// f5b), as `PmtuEvent::error`. None: no socket error, and a line of an older session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Why a Path MTU probe ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PmtuTrigger {
    DeepStart,
    LinkChange,
    #[serde(other)]
    Other,
}

/// The target of a Path MTU probe, by role: no address is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PmtuRole {
    Gateway,
    Internet,
    #[serde(other)]
    Other,
}

/// The echoes of one total packet size with "don't fragment" set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PmtuSize {
    /// The total IPv4 packet size in bytes.
    pub size: u16,
    pub sent: u8,
    pub answered: u8,
    /// The host refused the send: its interface MTU is smaller.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local_emsgsize: bool,
    /// The next-hop MTU of an ICMP "fragmentation needed" (type 3 code 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frag_needed_mtu: Option<u16>,
}

/// The raw results of one Path MTU probe of one target. No decision (spec §4 item 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PmtuEvent {
    pub iface: String,
    pub trigger: PmtuTrigger,
    pub target_role: PmtuRole,
    /// In the order 1500, 1492, 1480, 1460, 1400, 1280; it ends at the first size with all answers.
    #[serde(default)]
    pub sizes: Vec<PmtuSize>,
    /// The socket error that ended the probe (`permission`, `send_failed`, ...; review 0226 f5).
    /// None: no socket error (an empty `sizes` then means a cancel before the first send).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

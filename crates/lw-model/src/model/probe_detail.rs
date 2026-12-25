//! The detail of our own echo probes (task 0668): who refused one, an answer that came late, and the TTL of the
//! answers. It changes no result: `ok`, `err` and `rtt_ms` of
//! [`super::ProbeResult`] stay what they are without it. No type here has an address.
//! Spec: docs/design/lan-and-web-collection.md, rows A1 to A3.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The role of the sender of a refusal, from its address, which is not stored. The first role that fits is the one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RefusedBy {
    /// The measuring host itself: usually nobody answered its question for the hardware address (ARP, NDP).
    Own,
    /// The gateway of the path.
    Gateway,
    /// The known ISP hop of the run.
    IspHop,
    /// Another sender with an address that the internet does not route: a second router at home, or a device of the
    /// provider (the shared range of carrier-grade NAT is here too).
    Private,
    /// Another sender with a public address. For IPv6 it can be the gateway: a router often sends with its global
    /// address, and the path knows only the link-local one.
    Public,
    /// The system gave no usable address, or this is a role of a newer version.
    #[serde(other)]
    Other,
}

/// An ICMP or ICMPv6 error for our echo: a device said that it cannot deliver it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProbeRefusal {
    pub by: RefusedBy,
    /// The type of the ICMP message, as a number. Its meaning differs in the two families: the field of the probe
    /// (`gw` or `isp`, `gw6`) says which one it is.
    pub icmp_type: u8,
    /// The code of the ICMP message for this type, as a number.
    pub code: u8,
}

/// Which echo of a tick: the field of the sample that has its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EchoKind {
    /// The gateway: `gw`.
    Gw,
    /// The ISP hop: `isp`.
    Isp,
    /// One of the internet targets of the config: `net`.
    Internet,
    /// The IPv6 gateway: `gw6`.
    Gw6,
    /// One of the IPv6 internet targets of the config: `net6`.
    Internet6,
    /// A kind of a newer version.
    #[serde(other)]
    Other,
}

/// An answer that came after the time limit of its probe: the packet was late, not lost. The sample of the tick keeps
/// `timeout`. No event for a probe with `timeout`: no answer came in the 3 s after the limit, or nobody waited for it
/// (`echo_late_unwatched` of the counters, a sleep of the host, or the end of the session). Bounded for each path: 60
/// events at once, then 1 in 10 s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LateReply {
    pub iface: String,
    pub probe: EchoKind,
    /// The place of the target in its list of the config, from 0; 0 for a kind with one target.
    pub index: u32,
    /// The start of the tick that sent the echo: `t` of its sample. The event comes later than the answer, by up to one tick,
    /// or by up to a minute when the bound held it back.
    pub tick: DateTime<Utc>,
    /// From the send to the answer, in ms: more than the time limit of the probe. It has no host part.
    pub rtt_ms: f64,
    /// How often the bound left out an event `late_reply` or `reply_ttl` of this path since the one before. Absent: never. A
    /// change of the TTL that stays is tried again with each three equal values, and each try counts. So it is not a count of
    /// different changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<u64>,
}

/// The TTL of the answers of one target changed: another route, or another device behind the address. Stored after three
/// equal values in sequence that differ from the last stored one, so a route that changes with each packet gives no event.
/// No event does not say that the TTL stayed: ask `reader_state` of `echo_ttl` first. Shares the bound of [`LateReply`], so
/// it can come long after the change: `tick` has the time. The stop of a run stores the last value of each target that no
/// event has yet, also over the bound. A run that crashed has no such last events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct ReplyTtl {
    pub iface: String,
    pub probe: EchoKind,
    /// The place of the target in its list of the config, from 0; 0 for a kind with one target.
    pub index: u32,
    /// The start of the tick that sent the first echo with the new value: `t` of its sample. The value stayed for three answers
    /// or more from there. When it changed again later, that is an event of its own.
    pub tick: DateTime<Utc>,
    /// The TTL (IPv6: the hop limit) with which the answer arrived. Each router on the way takes 1 from the value that the
    /// target sent, usually 64, 128 or 255.
    pub ttl: u8,
    /// The value before. Absent: the first one of this run for the target, or its address changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u8>,
    /// As in [`LateReply`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProbeResult;

    #[test]
    fn a_refusal_is_a_field_only_when_one_came_and_a_new_role_reads_as_other() {
        let refused = Some(ProbeRefusal { by: RefusedBy::IspHop, icmp_type: 3, code: 1 });
        let r = ProbeResult { refused, ..ProbeResult::fail("timeout") };
        let line = r#"{"ok":false,"err":"timeout","refused":{"by":"isp_hop","icmp_type":3,"code":1}}"#;
        assert_eq!(serde_json::to_string(&r).unwrap(), line);
        assert_eq!(serde_json::from_str::<ProbeResult>(line).unwrap(), r);
        assert_eq!(serde_json::from_str::<ProbeResult>(r#"{"ok":false,"err":"timeout"}"#).unwrap().refused, None);
        let newer: ProbeRefusal = serde_json::from_str(r#"{"by":"modem","icmp_type":3,"code":0}"#).unwrap();
        assert_eq!(newer.by, RefusedBy::Other);
    }
}

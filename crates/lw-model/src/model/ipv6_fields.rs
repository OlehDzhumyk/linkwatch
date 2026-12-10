//! The IPv6 fields of a sample and of a link state (ADR 0012, task 0462). Collect only (owner
//! decision D2): no verdict, episode or incident reads them.
//!
//! They are flattened into [`super::Sample`] and [`super::LinkState`], so the JSON names stay those
//! of the ADR table (`gw6`, `link.ipv6`, ...). Every field is optional or a `false` that is not
//! written: a session before task 0462 has none of them, and an older reader skips them. Task 0462
//! measured the read cost of the flattened form against direct fields: the same within noise,
//! because the envelope already buffers its record (`Envelope::rec` is flattened).

use super::probe::ProbeResult;
use super::{MultiResult, PathState};
use serde::{Deserialize, Serialize};
use std::net::Ipv6Addr;

/// The IPv6 results of one path in one tick. All absent: not measured in this tick (`ipv6 =
/// "off"`, a link that is down, an observer fault, a round over its time limit, or a session
/// before task 0462; ADR 0012 rule 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[serde(default)]
pub struct Sample6 {
    /// ICMPv6 echo to `link.gateway6`; `rtt_ms` in ms, as `gw`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gw6: Option<ProbeResult>,
    /// ICMPv6 echo to the IPv6 internet targets (`[targets] internet6`), as `net`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net6: Option<MultiResult>,
    /// TCP connect over IPv6 (`[targets] tcp6`), as `tcp`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcp6: Option<MultiResult>,
    /// AAAA query over IPv6 transport; `ok` for NOERROR and NXDOMAIN, as `dns`. Its `server` stays
    /// empty: the field is `Ipv4Addr` (ADR 0012 rule 2), so the IPv6 resolver is not stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns6: Option<ProbeResult>,
    /// The kind of resolver that `dns6` asked (ADR 0012 rule 6, review 0462 r1 f3); set when
    /// `dns6` is. The address is never stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns6_class: Option<Dns6Class>,
    /// The IPv6 state of the path in this tick (ADR 0012 rule 3), with the variants of `state`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state6: Option<PathState>,
}

/// The kind of resolver of the AAAA query (`Sample6::dns6_class`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Dns6Class {
    /// An IPv6 server of the host: a per-link server of the path, or one of `/etc/resolv.conf` or
    /// the upstream file of systemd-resolved.
    Host,
    /// A public anycast resolver: the host has no IPv6 server of its own.
    Public,
}

impl Sample6 {
    /// True when no IPv6 field is set (nothing measured, nothing to write).
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The IPv6 part of a link state, read from `/proc/net/if_inet6` and `/proc/net/ipv6_route`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[serde(default)]
pub struct Link6 {
    /// The global address used for the probes (not tentative, not `dadfailed`, not deprecated).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipv6: Option<Ipv6Addr>,
    /// The monitor's own global address failed duplicate address detection (`IFA_F_DADFAILED`):
    /// an observer fault, never "no IPv6 here" (ADR 0012 rule 7).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub ipv6_dad_failed: bool,
    /// Next hop of the IPv6 default route of this interface, usually `fe80::/10`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway6: Option<Ipv6Addr>,
}

//! A change that the kernel reports over rtnetlink (task 0421): the payload of `EventKind::Rtnl`.
//!
//! The event time is the envelope `ts` (milliseconds): the time the listener read the message.
//! No address is stored. The change name gives the role: the address of this host
//! (`self_addr_*`) or the gateway (`default_route_*`, `gateway_*`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RtnlChange {
    /// The carrier came: cable plugged or Wi-Fi associated.
    LinkUp,
    LinkDown,
    /// The monitored name got a new kernel interface (re-plug, driver reload, rename).
    LinkAdded,
    /// The interface went away or got another name.
    LinkRemoved,
    SelfAddrAdded,
    SelfAddrRemoved,
    /// A default route through this interface appeared, or its gateway changed.
    DefaultRouteSet,
    DefaultRouteRemoved,
    /// The neighbour entry of the gateway is resolved, or has another MAC.
    GatewayReachable,
    /// The kernel could not resolve the gateway (neighbour state `FAILED`).
    GatewayFailed,
    /// Events are missing here: the kernel dropped them, or they were over the rate bound.
    Gap,
    /// The listener could not start: these changes are unknown for the session, not absent.
    NotSeen,
    /// A change this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum IpFamily {
    #[serde(rename = "ipv4")]
    V4,
    #[serde(rename = "ipv6")]
    V6,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct RtnlEvent {
    pub change: RtnlChange,
    /// None: the change is about the listener (`gap`, `not_seen`), not about one interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<String>,
    /// Address, route and gateway changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<IpFamily>,
    /// The MAC of the gateway, hashed with a random key of one listener run: equal values in one
    /// run mean the same device. The MAC itself is not stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway_mac_hash: Option<String>,
    /// `gap`: events over the rate bound that were not stored. None: the kernel lost them, and
    /// the count is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
}

impl RtnlEvent {
    /// A change with no other fact.
    pub fn new(change: RtnlChange, iface: Option<&str>) -> Self {
        Self { change, iface: iface.map(str::to_string), family: None, gateway_mac_hash: None, lost: None }
    }
}

//! DHCP lease facts of the event `dhcp_lease` (task 0425): roles and times only. A stored lease
//! has no host name, domain, client id, MAC or LAN address (docs/design/EVIDENCE-AND-CANARY.md 2.3).

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// The DHCP client whose file gave the lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseSource {
    Networkd,
    /// The internal client of NetworkManager. A current version stores the own address only, so
    /// the server, the DNS list and the times are unknown.
    NetworkManager,
    Dhclient,
    Dhcpcd,
    /// A client this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// What an address of a lease is, seen from the measuring host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum HostRole {
    /// The measuring host itself.
    #[serde(rename = "self")]
    Own,
    /// The router that the lease or the default route names.
    Gateway,
    /// Another address of a private, link-local or shared (CGNAT) range.
    Lan,
    /// An address outside those ranges.
    Public,
    /// A role this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// One server of a lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LeaseHost {
    pub role: HostRole,
    /// Stored for the role `public` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<Ipv4Addr>,
}

/// The lease of one interface. An absent field is unknown (the file does not state it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LeaseInfo {
    pub source: LeaseSource,
    /// The DHCP server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<LeaseHost>,
    /// The DNS servers of the lease, in the order of the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LeaseHost>>", optional))]
    pub dns: Vec<LeaseHost>,
    /// The start of the lease: the time that the file states, else the time of its last write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    /// Lease time, renewal time (T1) and rebinding time (T2), in seconds from `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebind_s: Option<u64>,
}

impl LeaseInfo {
    /// Sets `start` from a file or system time, so a reader needs no time library.
    pub fn started(mut self, at: Option<std::time::SystemTime>) -> Self {
        self.start = at.map(Into::into);
        self
    }
}

/// What differs from the last lease that was seen on the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseField {
    Server,
    /// The own address that the server gave (the address is not stored).
    Address,
    Dns,
    /// A new lease start that the file states.
    Start,
    /// A field this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// Why no lease was seen. Unknown, never "no lease".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LeaseNotSeen {
    NoFile,
    NoPermission,
    /// A file is there and cannot be read as a lease.
    Unreadable,
    /// The newest lease file states a lease whose time has passed.
    Expired,
    /// A reason this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

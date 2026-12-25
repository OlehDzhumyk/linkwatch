//! The public IPv4 address of a path (task 0225): the payload of `EventKind::PublicAddr`.
//!
//! The address is personal data: it is never stored. The event holds a salted hash of it (the salt
//! is the file `addr_salt` of the session, which never leaves the host) and its class. A reader
//! can tell "the same address" from "another address", never which one.

use serde::{Deserialize, Serialize};

/// Where the public address came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PublicAddrSource {
    /// A STUN Binding answer (RFC 8489) from a server of `targets.stun`.
    Stun,
    /// The outside address that the router of the path says over UPnP (`GetExternalIPAddress`, task 0687). The class
    /// `cgnat` or `private`: one more NAT is between the router and the internet. `unknown` here: a global address. The router says it
    /// and nobody on the internet saw it, so the class is never `public`.
    Upnp,
    /// A source this version does not know (for example from a newer version).
    #[serde(other)]
    Other,
}

/// What kind of address the internet sees for this path. With the source `upnp` it is the address that the router
/// says: `unknown` is then a global address that nobody on the internet confirmed, and `public` does not occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PublicAddrClass {
    /// A global address, and the ISP hop of the path is global too.
    Public,
    /// Carrier-grade NAT: the address or the ISP hop is in 100.64.0.0/10 (RFC 6598).
    Cgnat,
    /// The server saw a private (RFC 1918) address: one more NAT between the host and the server.
    Private,
    /// Not known: no ISP hop, a private ISP hop, a global address that only the router says (source `upnp`), or a
    /// class this version does not know.
    #[serde(other)]
    Unknown,
}

/// The public address of one path changed, or was first seen in this run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PublicAddrEvent {
    /// The path. With the source `upnp`: the path whose gateway is the router that answered, a wired one before
    /// Wi-Fi; empty when no path of the run has it as its gateway now.
    pub iface: String,
    pub source: PublicAddrSource,
    /// The first 16 hex digits of SHA-256(salt || address octets). The port is not part of it.
    /// Empty in a guest view.
    pub hash: String,
    pub class: PublicAddrClass,
}

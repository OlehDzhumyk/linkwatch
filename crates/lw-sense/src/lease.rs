//! DHCP leases (task 0425): the lease files of systemd-networkd, the internal client of
//! NetworkManager, dhclient and dhcpcd. [`LeaseWatch`] reads a file when its time or size changes
//! and gives one `dhcp_lease` event for a real change. Roles leave this module, never a LAN
//! address, a host name or a domain; [`LeaseWatch::server`] is the one exception. No path leaves
//! it either: a dhcpcd file name has the SSID.
//!
//! | Case                                  | Event                                            |
//! |---------------------------------------|--------------------------------------------------|
//! | first check, a lease                  | the lease, `changed` empty                       |
//! | first check, no source                | `not_seen` (`no_file`, `no_permission`)          |
//! | file half written                     | none; read again at the next check               |
//! | still half written at the third check | `not_seen: unreadable`, once                     |
//! | same content, new modification time   | none                                             |
//! | renewal with the same server          | none                                             |
//! | new server, own address or DNS list   | the lease, with `changed`                        |
//! | files of two clients or interfaces    | the newest file of the monitored interface       |
//! | file removed                          | `not_seen: no_file` once: unknown, not no lease  |
//! | seen again                            | the lease; `changed` against the last one seen   |
//! | stated start, lease time has passed   | `not_seen: expired`, once                        |
//! | no stated start (time of the file)    | never expired                                    |

mod dhclient;
mod dhcpcd;
mod find;
mod keyfile;
// The reads per system (docs/design/platform-seam.md): a file and its pair with the same functions.
#[cfg(target_os = "linux")]
mod sys;
#[cfg(not(target_os = "linux"))]
#[path = "lease/sys_other.rs"]
mod sys;
#[cfg(test)]
mod tests;
mod watch;

pub use find::LeaseDirs;
pub use watch::{LeaseIface, LeaseWatch};

use crate::model::{HostRole, Ipv4Scope, LeaseHost, LeaseInfo, LeaseSource};
use std::net::Ipv4Addr;
use std::time::SystemTime;

/// What one lease file states, with raw addresses. It stays inside this module ([`LeaseWatch::server`]).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Facts {
    source: LeaseSource,
    address: Option<Ipv4Addr>,
    server: Option<Ipv4Addr>,
    router: Option<Ipv4Addr>,
    dns: Vec<Ipv4Addr>,
    start: Option<SystemTime>,
    /// The file states `start`. Else it is the time of the last write of the file.
    stated_start: bool,
    lease_s: Option<u64>,
    renew_s: Option<u64>,
    rebind_s: Option<u64>,
}

impl Facts {
    fn empty(source: LeaseSource) -> Self {
        Self {
            source,
            address: None,
            server: None,
            router: None,
            dns: Vec::new(),
            start: None,
            stated_start: false,
            lease_s: None,
            renew_s: None,
            rebind_s: None,
        }
    }
}

/// The content of one lease file for one interface.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Parsed {
    Lease(Box<Facts>),
    /// A complete file with no lease for the interface.
    NoLease,
    /// Empty, cut off or not a lease: read it again.
    Incomplete,
}

/// An address of the lease; `0.0.0.0` means "not set".
fn addr(text: &str) -> Option<Ipv4Addr> {
    text.trim().parse().ok().filter(|a: &Ipv4Addr| !a.is_unspecified())
}

/// The role of `a`, seen from the host with the lease `f` on the interface `iface`. Only a
/// global address (`Ipv4Scope`, task 0486) is `public` and keeps its address; an address of a LAN
/// is `lan`, every other one `reserved` (task 0486 r2).
fn host(a: Ipv4Addr, f: &Facts, iface: &LeaseIface<'_>) -> LeaseHost {
    let role = if a.is_loopback() || Some(a) == f.address || Some(a) == iface.ipv4 {
        HostRole::Own
    } else if Some(a) == f.router || Some(a) == iface.gateway {
        HostRole::Gateway
    } else {
        HostRole::of_scope(Ipv4Scope::of(a))
    };
    LeaseHost { role, addr: (role == HostRole::Public).then_some(a) }
}

/// The stored form of a lease.
fn info(f: &Facts, iface: &LeaseIface<'_>) -> LeaseInfo {
    LeaseInfo {
        source: f.source,
        server: f.server.map(|a| host(a, f, iface)),
        dns: f.dns.iter().map(|a| host(*a, f, iface)).collect(),
        start: None,
        lease_s: f.lease_s,
        renew_s: f.renew_s,
        rebind_s: f.rebind_s,
    }
    .started(f.start)
}

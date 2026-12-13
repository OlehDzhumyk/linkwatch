//! The public address of a path as an event (task 0225): its salted hash, its class, and the rule
//! for when an answer becomes a `PublicAddr` event.
//!
//! The raw address lives only on the stack of [`Tracker::answer`]: it is hashed at once and never
//! stored, logged or returned.

use lw_model::{Ipv4Scope, PublicAddrClass, PublicAddrEvent, PublicAddrSource};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

/// The length of the salt (`addr_salt` of the session): 128 random bits.
pub const SALT_LEN: usize = 16;
/// Hex digits of the hash kept: 64 bits, enough to tell two addresses of one session apart.
const HASH_HEX: usize = 16;

/// The first [`HASH_HEX`] hex digits of SHA-256(salt || address octets). The port is not hashed:
/// a NAT gives a new port to each flow, and that is no change of the address.
pub fn addr_hash(salt: &[u8; SALT_LEN], addr: Ipv4Addr) -> String {
    let digest = Sha256::new().chain_update(salt).chain_update(addr.octets()).finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    hex[..HASH_HEX].to_string()
}

/// The class of the address `mapped` that a server saw, with the ISP hop of the path. The ranges
/// are those of [`Ipv4Scope`]; no other range list is kept.
///
/// * The server saw a shared (100.64/10) address: `cgnat`; a private one: `private`.
/// * A global address: the ISP hop decides. A shared hop: `cgnat` (the provider NATs before the
///   global address); a global hop: `public`; no hop or any other hop: `unknown`, never `public`.
pub fn class_of(mapped: Ipv4Addr, isp_hop: Option<Ipv4Addr>) -> PublicAddrClass {
    match Ipv4Scope::of(mapped) {
        Ipv4Scope::Shared => PublicAddrClass::Cgnat,
        Ipv4Scope::Private => PublicAddrClass::Private,
        Ipv4Scope::Global => match isp_hop.map(Ipv4Scope::of) {
            Some(Ipv4Scope::Shared) => PublicAddrClass::Cgnat,
            Some(Ipv4Scope::Global) => PublicAddrClass::Public,
            _ => PublicAddrClass::Unknown,
        },
        _ => PublicAddrClass::Unknown,
    }
}

/// What the caller does after an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Write this event.
    Emit(PublicAddrEvent),
    /// The server gives another address than before: ask the same server once more before an event.
    Reprobe,
    Nothing,
}

/// The public address state of one path in one run. A new run starts a new tracker: its first
/// answer gives an event again (with the same hash when the address and the salt are the same).
///
/// A NAT with an address pool can give each server another address. So each server has its own
/// last hash, and only a change at one server, seen twice in a row, gives an event. The first
/// answer of a server that was not asked before sets its last hash and gives no event (only the
/// first answer of the run does). No `Debug`: the salt must not reach a log line.
pub struct Tracker {
    iface: String,
    salt: [u8; SALT_LEN],
    last: Option<(String, PublicAddrClass)>,
    by_server: HashMap<SocketAddr, String>,
    pending: Option<(SocketAddr, String)>,
}

impl Tracker {
    pub fn new(iface: &str, salt: [u8; SALT_LEN]) -> Self {
        Self { iface: iface.into(), salt, last: None, by_server: HashMap::new(), pending: None }
    }

    /// One answer of `server`: the address it saw (`mapped`) and the ISP hop of the path now.
    pub fn answer(&mut self, server: SocketAddr, mapped: SocketAddrV4, isp_hop: Option<Ipv4Addr>) -> Next {
        let hash = addr_hash(&self.salt, *mapped.ip());
        let class = class_of(*mapped.ip(), isp_hop);
        let confirmed = self.pending.take().is_some_and(|p| p == (server, hash.clone()));
        let before = self.by_server.insert(server, hash.clone());
        match &self.last {
            None => self.emit(hash, class),
            Some((h, c)) if *h == hash => {
                if *c == class {
                    Next::Nothing
                } else {
                    self.emit(hash, class)
                }
            }
            // Another address than the last event: an event only when this server saw the change twice.
            Some(_) if confirmed => self.emit(hash, class),
            Some(_) => match before {
                Some(old) if old != hash => {
                    self.by_server.insert(server, old);
                    self.pending = Some((server, hash));
                    Next::Reprobe
                }
                // The first answer of this server, or the same address it gave before.
                _ => Next::Nothing,
            },
        }
    }

    fn emit(&mut self, hash: String, class: PublicAddrClass) -> Next {
        self.last = Some((hash.clone(), class));
        Next::Emit(PublicAddrEvent { iface: self.iface.clone(), source: PublicAddrSource::Stun, hash, class })
    }
}

#[cfg(test)]
#[path = "public_addr_tests.rs"]
mod tests;

//! Which user holds the sockets of the web port (task 0575): a command sends the owner token only
//! to a socket of the service. The facts are the kernel tables `/proc/net/tcp` and
//! `/proc/net/tcp6`. Each fact that is missing or not readable refuses ([`Refusal`]).
//!
//! The caller asks two questions: [`Sockets::listeners`] before the connect, and both that and
//! [`Sockets::connection`] on the open connection, before the token goes out. A listener alone
//! proves nothing about a connection: a program can accept it, close its listener and wait for the
//! service to start.

use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::Path;

/// The folder of the kernel tables. Only Linux has it.
const TABLES: &str = "/proc/net";
/// The state `TCP_LISTEN` in the column `st`.
const LISTEN: u8 = 0x0A;
/// The state `TCP_ESTABLISHED` in the column `st`.
const ESTABLISHED: u8 = 0x01;
/// Root can read the token file, so a socket of root learns nothing new.
const ROOT: u32 = 0;
/// The uid that the kernel shows for every user that a user namespace does not know
/// (`/proc/sys/kernel/overflowuid`). It names nobody, so it is never the service user.
const OVERFLOW_UID: u32 = 65534;

/// Why the token must not go out. No variant holds the token or a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The user of the service is not known; the text says why.
    NoServiceUser(String),
    /// A kernel table is missing, not readable or has a row that does not parse.
    Unreadable(String),
    /// Nothing listens on the address.
    NoListener,
    /// A user that is not the service user (`service`) and not root holds a socket.
    Foreign { uid: u32, service: u32 },
    /// The connection does not end at a socket that the service accepted.
    NotAccepted,
}

/// The user that the service runs as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceUser(u32);

impl ServiceUser {
    /// The owner of the data directory: systemd and the package give it to the service user. Who
    /// owns it can write the key file in it, and so has full access already (ADR 0021).
    pub fn of(data_dir: &Path) -> Result<Self, Refusal> {
        let meta = std::fs::metadata(data_dir).map_err(|e| Refusal::NoServiceUser(format!("it cannot be read ({})", e.kind())))?;
        Self::from_uid(owner(&meta))
    }

    fn from_uid(uid: Option<u32>) -> Result<Self, Refusal> {
        match uid {
            Some(OVERFLOW_UID) => Err(Refusal::NoServiceUser(format!("its owner is not known here (user id {OVERFLOW_UID})"))),
            Some(uid) => Ok(Self(uid)),
            None => Err(Refusal::NoServiceUser("this system does not show its owner".into())),
        }
    }

    fn check(self, uid: u32) -> Result<(), Refusal> {
        if uid == ROOT || uid == self.0 { Ok(()) } else { Err(Refusal::Foreign { uid, service: self.0 }) }
    }
}

#[cfg(unix)]
fn owner(meta: &std::fs::Metadata) -> Option<u32> {
    Some(std::os::unix::fs::MetadataExt::uid(meta))
}

#[cfg(not(unix))]
fn owner(_: &std::fs::Metadata) -> Option<u32> {
    None
}

/// One row of a table.
#[derive(Debug)]
struct Row {
    local: SocketAddr,
    remote: SocketAddr,
    state: u8,
    uid: u32,
    /// 0 for a connection that no program accepted yet.
    inode: u64,
}

/// The TCP sockets of this host, IPv4 and IPv6.
#[derive(Debug)]
pub struct Sockets(Vec<Row>);

impl Sockets {
    /// The tables of the kernel now.
    pub fn read() -> Result<Self, Refusal> {
        Self::read_in(Path::new(TABLES))
    }

    fn read_in(dir: &Path) -> Result<Self, Refusal> {
        let text = |name: &str| {
            std::fs::read_to_string(dir.join(name)).map_err(|e| Refusal::Unreadable(format!("cannot read {TABLES}/{name}: {}", e.kind())))
        };
        Self::parse(&text("tcp")?, &text("tcp6")?)
    }

    /// The rows of both tables. One row that does not parse refuses all: it can be the row of
    /// another program on the port.
    pub fn parse(tcp: &str, tcp6: &str) -> Result<Self, Refusal> {
        let mut rows = Vec::new();
        for (name, text) in [("tcp", tcp), ("tcp6", tcp6)] {
            let mut lines = text.lines();
            if !lines.next().is_some_and(|l| l.contains("local_address")) {
                return Err(Refusal::Unreadable(format!("{TABLES}/{name} has no header")));
            }
            for (i, line) in lines.enumerate() {
                let row = parse_row(line, name == "tcp6");
                rows.push(row.ok_or_else(|| Refusal::Unreadable(format!("row {} of {TABLES}/{name} has an unknown form", i + 1)))?);
            }
        }
        Ok(Self(rows))
    }

    /// Every socket that can take a new connection to `to` belongs to `user` or root, and there is
    /// at least one.
    pub fn listeners(&self, to: SocketAddr, user: ServiceUser) -> Result<(), Refusal> {
        let mut found = Err(Refusal::NoListener);
        for row in self.0.iter().filter(|r| r.state == LISTEN && takes(r.local, to)) {
            user.check(row.uid)?;
            found = Ok(());
        }
        found
    }

    /// The other end of the open connection from `own` to `to` is a socket that the service
    /// accepted. Two rows prove nothing: one without an inode (no accept yet; it shows the uid of
    /// the listener or 0), and one of uid 0 when no listener on the address belongs to root. The
    /// kernel can accept for a program (the TCP socket under an `AF_SMC` one): that socket shows
    /// uid 0 while an unprivileged user holds the connection.
    pub fn connection(&self, to: SocketAddr, own: SocketAddr, user: ServiceUser) -> Result<(), Refusal> {
        let root_listens = self.0.iter().any(|r| r.state == LISTEN && r.uid == ROOT && takes(r.local, to));
        let mut found = Err(Refusal::NotAccepted);
        for row in self.0.iter().filter(|r| same(r.local, to) && same(r.remote, own)) {
            if row.state != ESTABLISHED || row.inode == 0 || (row.uid == ROOT && !root_listens) {
                return Err(Refusal::NotAccepted);
            }
            user.check(row.uid)?;
            found = Ok(());
        }
        found
    }
}

/// The same address and port; an IPv4-mapped IPv6 address is its IPv4 address.
fn same(a: SocketAddr, b: SocketAddr) -> bool {
    a.port() == b.port() && a.ip().to_canonical() == b.ip().to_canonical()
}

/// Whether a listener on `local` can take a connection to `to`. `[::]` takes IPv4 too, unless it is
/// IPv6 only; the table does not tell, so it counts.
fn takes(local: SocketAddr, to: SocketAddr) -> bool {
    let any = match local.ip().to_canonical() {
        IpAddr::V4(ip) => ip.is_unspecified() && to.ip().to_canonical().is_ipv4(),
        IpAddr::V6(ip) => ip.is_unspecified(),
    };
    same(local, to) || (any && local.port() == to.port())
}

/// `sl local remote st tx:rx tr:when retrnsmt uid timeout inode ...`
fn parse_row(line: &str, v6: bool) -> Option<Row> {
    let f: Vec<&str> = line.split_whitespace().collect();
    Some(Row {
        local: parse_addr(f.get(1)?, v6)?,
        remote: parse_addr(f.get(2)?, v6)?,
        state: u8::from_str_radix(f.get(3)?, 16).ok()?,
        uid: f.get(7)?.parse().ok()?,
        inode: f.get(9)?.parse().ok()?,
    })
}

/// `0100007F:1F90`: the address as 32-bit words in the byte order of this host, then the port.
fn parse_addr(text: &str, v6: bool) -> Option<SocketAddr> {
    let (ip, port) = text.split_once(':')?;
    let hex = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex(ip, if v6 { 32 } else { 8 }) || !hex(port, 4) {
        return None;
    }
    let word = |i: usize| u32::from_str_radix(ip.get(i * 8..i * 8 + 8)?, 16).ok().map(u32::to_ne_bytes);
    let ip = if v6 {
        let mut bytes = [0u8; 16];
        for (i, chunk) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *chunk = word(i)?;
        }
        IpAddr::V6(Ipv6Addr::from(bytes))
    } else {
        IpAddr::from(word(0)?)
    };
    Some(SocketAddr::new(ip, u16::from_str_radix(port, 16).ok()?))
}

#[cfg(test)]
#[path = "service_socket_tests.rs"]
mod tests;

//! What `linkwatch web token` and `check` ask the host about the web UI (task 0440,
//! docs/design/web-token.md §5): who answers on the listen address, the IPv4 addresses to open,
//! the host name, and the group of the token file. No subprocess; every network call has a timeout.

use lw_model::LinkState;
use lw_sense::link::AddressNames;
use std::io::{Read as _, Write as _};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

/// The first line of `crates/lw-web/src/signin.css`. Only linkwatch serves it at
/// [`SIGNIN_STYLE_PATH`]: that tells the running service from another program on the port.
pub const SIGNIN_STYLE_MARKER: &str = "/* linkwatch sign-in page";

/// A path that every linkwatch UI serves without a token, in every access mode.
const SIGNIN_STYLE_PATH: &str = "/signin.css";

/// Longest wait for the connect, and for one whole answer. Reason: the UI is on this host or on the
/// home network, where an answer takes milliseconds; a person waits at most 2 s for one question.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

/// The most bytes read of the answer: the header and the whole style (about 3 KB), so that the
/// connection stays usable for a next request.
const MAX_ANSWER_BYTES: usize = 16 * 1024;

/// Who answers on the listen address of the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAnswer {
    /// The linkwatch UI.
    Linkwatch,
    /// Another program holds the port.
    Other,
    /// Nothing listens (the connection is refused or the address is not reachable).
    Nothing,
    /// No answer within [`ANSWER_TIMEOUT`]: nothing can be said about the address.
    Unknown,
}

/// The address to ask for `listen`: an unspecified address (`0.0.0.0`, `[::]`) is asked on the
/// loopback address of its family.
pub fn probe_addr(listen: SocketAddr) -> SocketAddr {
    let ip = match listen.ip() {
        IpAddr::V4(v4) if v4.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(v6) if v6.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, listen.port())
}

/// Asks the address `listen` for the sign-in style of linkwatch.
pub fn ui_answers(listen: SocketAddr) -> UiAnswer {
    let addr = probe_addr(listen);
    match connect(addr) {
        Ok(mut s) => ask_style(&mut s, addr, "close"),
        Err(answer) => answer,
    }
}

/// A connection to `addr`; the connect and each write end after [`ANSWER_TIMEOUT`]. Read an answer
/// with [`read_answer`], which has one deadline.
pub fn connect(addr: SocketAddr) -> Result<TcpStream, UiAnswer> {
    let s =
        TcpStream::connect_timeout(&addr, ANSWER_TIMEOUT).map_err(|e| if timed_out(&e) { UiAnswer::Unknown } else { UiAnswer::Nothing })?;
    let _ = s.set_write_timeout(Some(ANSWER_TIMEOUT));
    Ok(s)
}

/// Asks for the sign-in style on an open connection to `addr`. After [`UiAnswer::Linkwatch`] the
/// connection takes a next request (linkwatch keeps it open).
pub fn ui_on(s: &mut TcpStream, addr: SocketAddr) -> UiAnswer {
    ask_style(s, addr, "keep-alive")
}

fn ask_style(s: &mut TcpStream, addr: SocketAddr, connection: &str) -> UiAnswer {
    let req = format!("GET {SIGNIN_STYLE_PATH} HTTP/1.0\r\nHost: {addr}\r\nConnection: {connection}\r\n\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return UiAnswer::Other;
    }
    let (buf, read) = read_answer(s, MAX_ANSWER_BYTES);
    match classify_answer(&String::from_utf8_lossy(&buf)) {
        UiAnswer::Other if read.is_err_and(|e| timed_out(&e)) => UiAnswer::Unknown,
        answer => answer,
    }
}

/// Reads one answer: to the end of the body that `Content-Length` names, else to the end of the
/// stream, and at most about `max` bytes. The whole answer has one deadline ([`ANSWER_TIMEOUT`]): a
/// program that sends one byte now and then does not hold the caller.
pub fn read_answer(s: &mut TcpStream, max: usize) -> (Vec<u8>, std::io::Result<()>) {
    let deadline = Instant::now() + ANSWER_TIMEOUT;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while buf.len() < max && !complete(&buf) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return (buf, Err(std::io::ErrorKind::TimedOut.into()));
        }
        // A socket without a read timeout could wait for ever.
        if let Err(e) = s.set_read_timeout(Some(left)) {
            return (buf, Err(e));
        }
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return (buf, Err(e)),
        }
    }
    (buf, Ok(()))
}

/// The header and the body that its `Content-Length` names are in `answer`.
fn complete(answer: &[u8]) -> bool {
    let Some(end) = answer.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&answer[..end]);
    let named = head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("content-length"));
    named.and_then(|(_, v)| v.trim().parse::<usize>().ok()).is_some_and(|len| answer.len() - end - 4 >= len)
}

/// A socket timeout is `WouldBlock` on Unix for a read, `TimedOut` for a connect.
pub fn timed_out(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
}

/// What a person finds now at the addresses of a planned listen address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The linkwatch UI answers there.
    Open,
    /// Only this computer (`127.0.0.1`) gets an answer: the running service still has its old
    /// listen address, and a restart moves it (review 0444 r1 f1).
    AfterRestart,
    /// Another program holds the port.
    Other,
    /// Nothing listens.
    Nothing,
    /// No answer in time.
    Unknown,
}

/// Asks the running service about `listen`; the token file only says where a new start listens.
/// An unspecified `listen` is asked on the first address of `lan`, not on loopback: a service that
/// listens on loopback only answers there too. Gives the address that decided the result.
pub fn reach(listen: SocketAddr, lan: Option<Ipv4Addr>, answer: fn(SocketAddr) -> UiAnswer) -> (Reach, SocketAddr) {
    let target = match lan {
        Some(ip) if listen.ip().is_unspecified() => SocketAddr::new(ip.into(), listen.port()),
        _ => listen,
    };
    let found = match answer(target) {
        UiAnswer::Linkwatch => Reach::Open,
        UiAnswer::Other => Reach::Other,
        UiAnswer::Unknown => Reach::Unknown,
        UiAnswer::Nothing if probe_addr(target).ip().is_loopback() => Reach::Nothing,
        UiAnswer::Nothing => match answer(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), listen.port())) {
            UiAnswer::Linkwatch => Reach::AfterRestart,
            UiAnswer::Unknown => Reach::Unknown,
            UiAnswer::Other | UiAnswer::Nothing => Reach::Nothing,
        },
    };
    (found, target)
}

/// Linkwatch answers 200 with the marker as the first line of the body.
fn classify_answer(text: &str) -> UiAnswer {
    let ok = text.lines().next().is_some_and(|l| l.split_whitespace().nth(1) == Some("200"));
    let body = text.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    if ok && body.starts_with(SIGNIN_STYLE_MARKER) { UiAnswer::Linkwatch } else { UiAnswer::Other }
}

/// The addresses that [`up_ipv4`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpAddresses {
    pub found: Vec<(String, Ipv4Addr)>,
    /// False: the interfaces of this host were not read, so it can have other addresses.
    pub all_read: bool,
}

/// The IPv4 addresses of this host that another device can open, with the interface name; the
/// physical interfaces first. `named`: the interfaces of `[[interfaces]]`. The rule which
/// interfaces count is `lw_sense::link::address_names_in`; each must be up.
pub fn up_ipv4(named: &[String]) -> UpAddresses {
    up_ipv4_in(Path::new(lw_sense::link::SYS_NET), named, lw_sense::link::read)
}

/// [`up_ipv4`] under the sysfs directory `root` with the link state that `read` gives (fakes in
/// tests).
pub fn up_ipv4_in(root: &Path, named: &[String], read: impl Fn(&str) -> Option<LinkState>) -> UpAddresses {
    let AddressNames { names, mut all_read } = lw_sense::link::address_names_in(root, named);
    let found = names
        .into_iter()
        .filter_map(|name| {
            let Some(st) = read(&name) else {
                // An unread link can have an address that this list then does not have.
                all_read = false;
                return None;
            };
            let ip = st.ipv4.filter(|ip| st.up && !ip.is_loopback())?;
            Some((name, ip))
        })
        .collect();
    UpAddresses { found, all_read }
}

/// The host name of this computer, for the `<name>.local` line.
pub fn hostname() -> Option<String> {
    ["/proc/sys/kernel/hostname", "/etc/hostname"]
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .find(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// The effective user is root (Linux `/proc/self/status`; elsewhere: not known, so false).
pub fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status").ok().is_some_and(|s| effective_uid(&s) == Some(0))
}

fn effective_uid(status: &str) -> Option<u32> {
    status.lines().find_map(|l| l.strip_prefix("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

/// The id of the group `name` from `/etc/group` (the package makes a system group there).
pub fn group_id(name: &str) -> Option<u32> {
    group_id_in(&std::fs::read_to_string("/etc/group").ok()?, name)
}

fn group_id_in(text: &str, name: &str) -> Option<u32> {
    text.lines().find_map(|l| {
        let mut f = l.split(':');
        (f.next()? == name).then_some(())?;
        f.nth(1)?.parse().ok()
    })
}

#[cfg(test)]
#[path = "web_access_tests.rs"]
mod tests;

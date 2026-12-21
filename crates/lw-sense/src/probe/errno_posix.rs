//! What a socket error number means on a system with POSIX numbers (Linux, macOS). `libc` gives
//! the numbers of the system it is compiled for. The pair for Windows is `errno_windows.rs`: there
//! `libc::E*` are numbers of the C runtime, and no socket call returns them.

use super::FD_LIMIT;

/// The probe error code of the error number `raw`; `None`: no code of its own.
pub(crate) fn code(raw: i32) -> Option<&'static str> {
    Some(match raw {
        libc::ENETUNREACH | libc::EHOSTUNREACH | libc::EHOSTDOWN => "unreachable",
        libc::ENETDOWN => "net_down",
        libc::ENODEV => "no_device",
        libc::EPERM | libc::EACCES => "permission",
        libc::ECONNREFUSED => "refused",
        libc::EADDRNOTAVAIL => "no_addr",
        libc::EMFILE | libc::ENFILE => FD_LIMIT,
        _ => return None,
    })
}

/// After the request left the host: a rejection from the network (`super::v6::code_at`).
pub(crate) fn is_rejection(raw: i32) -> bool {
    matches!(raw, libc::EACCES | libc::EPERM)
}

/// The first `connect` of a non-blocking TCP socket: the SYN is on its way.
pub(crate) fn is_connect_pending(raw: i32) -> bool {
    raw == libc::EINPROGRESS
}

/// The host refused the send: the packet is larger than the interface MTU.
pub(crate) fn is_too_big(raw: i32) -> bool {
    raw == libc::EMSGSIZE
}

/// A UDP `connect` that only looks up a route: the host has no route, or no such address family.
pub(crate) fn is_no_route(raw: i32) -> bool {
    matches!(raw, libc::ENETUNREACH | libc::EHOSTUNREACH | libc::EADDRNOTAVAIL | libc::EAFNOSUPPORT)
}

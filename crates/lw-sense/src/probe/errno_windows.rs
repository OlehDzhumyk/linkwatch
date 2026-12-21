//! What a socket error number means on Windows: the Winsock numbers (`WSAE*` of `<winsock2.h>`).
//! `libc::E*` compiles on Windows too, but it gives the numbers of the C runtime, which no socket
//! call returns. So this table has its own numbers. The pair is `errno_posix.rs`.
//!
//! Winsock has no number for "no such device" (ENODEV) and none for a full system table (ENFILE).

use super::FD_LIMIT;

const WSAEACCES: i32 = 10013;
const WSAEMFILE: i32 = 10024;
const WSAEWOULDBLOCK: i32 = 10035;
const WSAEMSGSIZE: i32 = 10040;
const WSAEAFNOSUPPORT: i32 = 10047;
const WSAEADDRNOTAVAIL: i32 = 10049;
const WSAENETDOWN: i32 = 10050;
const WSAENETUNREACH: i32 = 10051;
const WSAECONNREFUSED: i32 = 10061;
const WSAEHOSTDOWN: i32 = 10064;
const WSAEHOSTUNREACH: i32 = 10065;

/// The probe error code of the error number `raw`; `None`: no code of its own.
pub(crate) fn code(raw: i32) -> Option<&'static str> {
    Some(match raw {
        WSAENETUNREACH | WSAEHOSTUNREACH | WSAEHOSTDOWN => "unreachable",
        WSAENETDOWN => "net_down",
        WSAEACCES => "permission",
        WSAECONNREFUSED => "refused",
        WSAEADDRNOTAVAIL => "no_addr",
        WSAEMFILE => FD_LIMIT,
        _ => return None,
    })
}

/// After the request left the host: a rejection from the network. Never on Windows: WSAEACCES is
/// also the answer of a filter on this host (the firewall), and a local error must not count as
/// loss. It stays `permission`, "not measured".
pub(crate) fn is_rejection(_raw: i32) -> bool {
    false
}

/// The first `connect` of a non-blocking TCP socket: the SYN is on its way. Winsock says
/// WSAEWOULDBLOCK here, not WSAEINPROGRESS.
pub(crate) fn is_connect_pending(raw: i32) -> bool {
    raw == WSAEWOULDBLOCK
}

/// The host refused the send: the packet is larger than the interface MTU.
pub(crate) fn is_too_big(raw: i32) -> bool {
    raw == WSAEMSGSIZE
}

/// A UDP `connect` that only looks up a route: the host has no route, or no such address family.
pub(crate) fn is_no_route(raw: i32) -> bool {
    matches!(raw, WSAENETUNREACH | WSAEHOSTUNREACH | WSAEADDRNOTAVAIL | WSAEAFNOSUPPORT)
}

/// The table is portable code, so the Linux CI runs these tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::is_local_error;

    /// Each row: the Winsock number, its code, and whether the probe never left the host.
    #[test]
    fn each_winsock_number_has_its_code() {
        let rows = [
            (10051, "unreachable", false),
            (10065, "unreachable", false),
            (10064, "unreachable", false),
            (10061, "refused", false),
            (10050, "net_down", true),
            (10013, "permission", true),
            (10049, "no_addr", true),
            (10024, FD_LIMIT, true),
        ];
        for (raw, want, local) in rows {
            assert_eq!(code(raw), Some(want), "{raw}");
            assert_eq!(is_local_error(want), local, "{raw} {want}");
        }
        // WSAENOBUFS, WSAEINVAL, WSAECONNRESET: the fallback code of the stage.
        for raw in [10055, 10022, 10054] {
            assert_eq!(code(raw), None, "{raw}");
        }
    }

    /// The numbers of the C runtime (`libc::E*` on Windows) and of Linux mean nothing here.
    #[test]
    fn a_posix_number_has_no_meaning() {
        for raw in 1..200 {
            assert_eq!(code(raw), None, "{raw}");
            assert!(!is_rejection(raw) && !is_connect_pending(raw) && !is_too_big(raw) && !is_no_route(raw), "{raw}");
        }
    }

    #[test]
    fn the_other_questions_have_winsock_numbers() {
        assert!(is_connect_pending(10035));
        assert!(!is_connect_pending(10036), "WSAEINPROGRESS: a blocking call runs, no SYN left");
        assert!(is_too_big(10040));
        for raw in [10051, 10065, 10049, 10047] {
            assert!(is_no_route(raw), "{raw}");
        }
        assert!(!is_no_route(10013), "a local block is not \"no route\"");
        assert!(!is_rejection(10013), "a block by the local firewall is not loss");
    }
}

//! The bytes of the kernel, the kernels that are not asked, and one real connection per family.

use super::*;
use crate::probe::{tcp, tcp6};
use std::net::{SocketAddr, TcpListener, TcpStream};

/// An answer of `len` bytes with the given values at their offsets and 0xEE in each other byte.
fn answer(len: usize, values: &[(usize, u32)]) -> Vec<u8> {
    let mut bytes = vec![0xEE; len];
    for (at, value) in values {
        if let Some(place) = bytes.get_mut(*at..at + 4) {
            place.copy_from_slice(&value.to_ne_bytes());
        }
    }
    bytes
}

/// Task 0642, row B1. The offsets are numbers here on purpose: they are the ones of the kernel header.
#[test]
fn a_full_answer_gives_the_counters_and_a_short_one_gives_nothing() {
    let values = [(20, 1448), (60, 1492), (68, 20_000), (92, 31_250), (100, 0), (148, 12_345), (152, 48_000), (224, 7)];
    let want = SpeedTcp { min_rtt_ms: 12.345, rcv_rtt_ms: Some(31.25), out_of_order: 7, segments_in: 48_000, rcv_mss: 1448, pmtu: 1492 };
    let rows = [
        ("Linux 5.4", 232, true),
        ("a newer kernel", 280, true),
        ("an old kernel", 104, false),
        ("one byte less", 231, false),
        ("no bytes", 0, false),
    ];
    for (case, len, full) in rows {
        let info = Info::parse(&answer(len, &values));
        assert_eq!(info.and_then(Info::download), full.then(|| want.clone()), "{case}");
        assert_eq!(info.and_then(Info::handshake), full.then_some(Duration::from_millis(20)), "{case}");
    }
}

/// The libc of the build has the same fields at the same places.
#[test]
fn the_offsets_are_those_of_the_kernel_header() {
    use std::mem::offset_of;
    let rows = [
        (offset::RCV_MSS, offset_of!(libc::tcp_info, tcpi_rcv_mss)),
        (offset::PMTU, offset_of!(libc::tcp_info, tcpi_pmtu)),
        (offset::RTT, offset_of!(libc::tcp_info, tcpi_rtt)),
        (offset::RCV_RTT, offset_of!(libc::tcp_info, tcpi_rcv_rtt)),
        (offset::TOTAL_RETRANS, offset_of!(libc::tcp_info, tcpi_total_retrans)),
        (offset::MIN_RTT, offset_of!(libc::tcp_info, tcpi_min_rtt)),
        (offset::DATA_SEGS_IN, offset_of!(libc::tcp_info, tcpi_data_segs_in)),
        (offset::RCV_OOOPACK, offset_of!(libc::tcp_info, tcpi_rcv_ooopack)),
        (LEN, offset_of!(libc::tcp_info, tcpi_snd_wnd) + 4),
    ];
    for (ours, header) in rows {
        assert_eq!(ours, header);
    }
}

/// A value that the kernel does not have is no value, never 0 ms.
#[test]
fn a_time_that_the_kernel_did_not_measure_is_absent() {
    let full = Info { rtt: 20_000, min_rtt: 12_000, rcv_rtt: 31_000, ..Info::default() };
    let rcv_rtt = |i: Info| i.download().map(|t| t.rcv_rtt_ms);
    assert_eq!((full.handshake(), rcv_rtt(full)), (Some(Duration::from_millis(20)), Some(Some(31.0))));
    assert_eq!(rcv_rtt(Info { rcv_rtt: 0, ..full }), Some(None), "no estimate");
    assert_eq!(rcv_rtt(Info { min_rtt: u32::MAX, ..full }), None, "no round trip at all");
    assert_eq!(Info { rtt: 0, ..full }.handshake(), None, "no round trip of the handshake");
    // The connect time holds the wait for the lost SYN, the time of the kernel does not.
    assert_eq!(Info { total_retrans: 1, ..full }.handshake(), None, "a SYN that was sent again");
}

#[test]
fn a_kernel_below_5_4_is_not_asked() {
    let rows = [
        ("5.4.0-1-generic\n", true),
        ("5.10.0", true),
        ("6.8.0-45-generic\n", true),
        ("10.0", true),
        ("5.4-rc1", true),
        ("5.3.18-lp152\n", false),
        ("4.19.0", false),
        ("2.6.32", false),
        ("5", false),
        ("", false),
        ("not a release", false),
        ("99999999999.1", false),
    ];
    for (release, want) in rows {
        assert_eq!(release_is_new_enough(release), want, "{release:?}");
    }
}

/// A file that cannot be read now must not switch the source off for the whole run.
#[test]
fn a_failed_read_of_the_release_is_asked_again_and_an_answer_is_kept() {
    let answer = OnceLock::new();
    let (missing, real) = (Path::new("/proc/no-such-file"), Path::new(RELEASE_FILE));
    assert!(!known_or_look(&answer, missing), "no answer now");
    assert!(known_or_look(&answer, real), "the next probe looks again");
    assert!(known_or_look(&answer, missing), "the answer is kept");
}

sockopt_impl!(
    /// More bytes than a kernel has: its answer is shorter than the type, as 104 bytes are for 232.
    TooLong,
    GetOnly,
    libc::IPPROTO_TCP,
    libc::TCP_INFO,
    [u8; 4096]
);

/// nix panics on a short answer. The panic must end in the first look, and so must a refusal.
#[test]
fn a_short_answer_of_the_kernel_does_not_stop_the_program() {
    let tcp = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    let udp = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
    assert!(!answers_in_full(|| getsockopt(&tcp, TooLong)), "a short answer");
    assert!(!answers_in_full(|| getsockopt(&udp, TcpInfo)), "a refusal");
    assert!(answers_in_full(|| getsockopt(&tcp, TcpInfo)), "this kernel gives all bytes");
    assert_eq!((handshake(&udp), of_download(&udp)), (None, None));
}

/// Both families, through the real probes. A refusal is an answer with no open socket.
#[tokio::test]
async fn a_probe_of_an_open_port_has_a_host_part_and_a_refused_one_has_none() {
    let wait = Duration::from_secs(5);
    for ip in ["127.0.0.1", "::1"] {
        let ip: std::net::IpAddr = ip.parse().unwrap();
        // A container can be without IPv6.
        let Ok(open) = TcpListener::bind((ip, 0)) else {
            assert!(ip.is_ipv6(), "no IPv4 loopback");
            continue;
        };
        let closed = TcpListener::bind((ip, 0)).unwrap().local_addr().unwrap();
        for (to, answers) in [(open.local_addr().unwrap(), true), (closed, false)] {
            let mut results = vec![tcp::connect("lo", to, wait).await];
            if let SocketAddr::V6(to) = to {
                results.push(tcp6::connect("lo", to, wait).await);
            }
            for r in results {
                let rtt = r.rtt_ms.unwrap_or_default();
                assert!(r.ok && r.err.is_none(), "{to}: {r:?}");
                assert_eq!(r.host_ms.is_some(), answers, "{to}: {r:?}");
                assert!(r.host_ms.is_none_or(|h| h.is_sign_positive() && h <= rtt + 0.01), "{to}: {r:?}");
            }
        }
    }
}

/// The counters of a real connection, also after the peer ended it.
#[test]
fn a_connection_that_got_data_has_its_counters() {
    use std::io::{Read, Write};
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut us = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    let (mut peer, _) = l.accept().unwrap();
    us.write_all(b"get").unwrap();
    peer.write_all(&[7; 20_000]).unwrap();
    drop(peer);
    let mut got = Vec::new();
    // The peer did not read our request, so the end can be a reset.
    let _ = us.read_to_end(&mut got);
    let tcp = of_download(&us).expect("counters");
    assert!(tcp.segments_in > 0 && tcp.pmtu > 0 && tcp.rcv_mss > 0, "{tcp:?}");
    assert!((0.0..5000.0).contains(&tcp.min_rtt_ms), "{tcp:?}");
}

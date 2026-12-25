//! The echo and its kernel time stamps on real sockets of the loopback interface. UDP, not ICMP: the
//! CI container refuses ping sockets. The option, the stamps and this code are the same for both.

use crate::model::{EchoKind, ProbeRefusal, RefusedBy};
use crate::probe::KeepOn;
use crate::probe::echo::*;
use nix::sys::socket::{TimestampingFlag, setsockopt, sockopt};
use socket2::{Domain, Type};
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use tokio::io::Interest;

const V4: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const V6: IpAddr = IpAddr::V6(Ipv6Addr::LOCALHOST);
const PING: &[u8] = b"ping";
const PONG: &[u8] = b"pong";
/// The delay that a test makes, and the least that the stamps must show of it: the timer counts in
/// ms and NTP can turn the wall clock a little.
const DELAY: Duration = Duration::from_millis(40);
const SEEN_MS: f64 = 39.5;
/// Echoes until one has a host part: the kernel turns the stamps on some time after the first request.
const TRIES: usize = 200;

/// Waits without blocking the thread.
async fn wait(d: Duration) {
    let _ = tokio::time::timeout(d, std::future::pending::<()>()).await;
}

/// Blocks this thread, as a busy host does.
fn block(d: Duration) {
    let (_keep, rx) = std::sync::mpsc::channel::<()>();
    let _ = rx.recv_timeout(d);
}

fn socket_to(peer: SocketAddr) -> Socket {
    let sock = Socket::new(Domain::for_address(peer), Type::DGRAM, None).unwrap();
    sock.set_nonblocking(true).unwrap();
    sock.connect(&peer.into()).unwrap();
    sock
}

/// One echo to a peer on `ip` that answers with `answer`, on this thread. `ask` gives the stamps.
async fn echo_to<F: Future<Output = ()>>(
    ip: IpAddr,
    ask: fn(&Socket) -> Stamps,
    answer: impl Fn(UdpSocket, SocketAddr) -> F,
) -> ProbeResult {
    let peer = UdpSocket::bind((ip, 0)).await.unwrap();
    let sock = socket_to(peer.local_addr().unwrap());
    let stamps = ask(&sock);
    let deadline = deadline_after(Duration::from_secs(2));
    let answered = async {
        let (_, from) = peer.recv_from(&mut [0u8; 32]).await.unwrap();
        answer(peer, from).await;
    };
    tokio::join!(echo_with(stamps, sock, PING, deadline, |p| p == PONG), answered).0
}

async fn at_once(peer: UdpSocket, to: SocketAddr) {
    peer.send_to(PONG, to).await.unwrap();
}

/// The first echo that has a host part: (RTT, host part).
async fn measured<F: Future<Output = ()>>(ip: IpAddr, answer: impl Fn(UdpSocket, SocketAddr) -> F) -> (f64, f64) {
    for _ in 0..TRIES {
        let r = echo_to(ip, Stamps::ask, &answer).await;
        assert!(r.ok, "{r:?}");
        if let (Some(rtt), Some(host)) = (r.rtt_ms, r.host_ms) {
            return (rtt, host);
        }
        wait(Duration::from_millis(1)).await;
    }
    panic!("no echo of {TRIES} has a host part");
}

#[tokio::test]
async fn an_echo_has_a_host_part_within_its_rtt() {
    let _keep = KeepOn::open().unwrap();
    for ip in [V4, V6] {
        let (rtt, host) = measured(ip, at_once).await;
        assert!((0.0..=rtt + 0.01).contains(&host), "{ip}: {host} of {rtt} ms");
    }
}

/// Step A1: the reply is in the kernel for 40 ms before this program reads it.
#[tokio::test]
async fn a_late_read_of_our_own_is_the_host_part() {
    let _keep = KeepOn::open().unwrap();
    for ip in [V4, V6] {
        let (rtt, host) = measured(ip, async |peer, to| {
            at_once(peer, to).await;
            block(DELAY);
        })
        .await;
        assert!(host >= SEEN_MS, "{ip}: {host} of {rtt} ms");
    }
}

/// The other side: the delay is not ours. A packet that is not our reply comes at once, and its
/// stamp must not go to the reply.
#[tokio::test]
async fn a_late_reply_is_not_the_host_part() {
    let _keep = KeepOn::open().unwrap();
    for ip in [V4, V6] {
        let (rtt, host) = measured(ip, async |peer, to| {
            peer.send_to(b"a late reply to an earlier echo", to).await.unwrap();
            wait(DELAY).await;
            at_once(peer, to).await;
        })
        .await;
        assert!(rtt - host >= SEEN_MS, "{ip}: {host} of {rtt} ms");
    }
}

fn only_reply_stamp(sock: &Socket) -> Stamps {
    Stamps::ask_for(sock, TimestampingFlag::SOF_TIMESTAMPING_RX_SOFTWARE | TimestampingFlag::SOF_TIMESTAMPING_SOFTWARE)
}

/// `OPT_RX_FILTER` of `<linux/net_tstamp.h>` (Linux 6.12): no reply stamp for a socket that did not ask
/// for it. Without it the kernel gives the reply stamp that another socket asked for. An older
/// kernel refuses the option, which is the row "refused".
const OPT_RX_FILTER: u32 = 1 << 17;

fn only_send_stamp(sock: &Socket) -> Stamps {
    let more = TimestampingFlag::from_bits_retain(nix::libc::SOF_TIMESTAMPING_TX_SCHED | OPT_RX_FILTER);
    let id = TimestampingFlag::SOF_TIMESTAMPING_OPT_ID | TimestampingFlag::SOF_TIMESTAMPING_OPT_TSONLY;
    Stamps::ask_for(sock, more | id | TimestampingFlag::SOF_TIMESTAMPING_SOFTWARE)
}

/// A flag that no kernel knows: the option call fails.
fn refused(sock: &Socket) -> Stamps {
    Stamps::ask_for(sock, TimestampingFlag::from_bits_retain(1 << 31))
}

#[tokio::test]
async fn an_echo_without_a_stamp_has_the_same_result_and_no_host_part() {
    let _keep = KeepOn::open().unwrap();
    measured(V4, at_once).await; // The kernel gives stamps now.
    for (case, ask) in
        [("no send stamp", only_reply_stamp as fn(&Socket) -> Stamps), ("no reply stamp", only_send_stamp), ("refused", refused)]
    {
        let r = echo_to(V4, ask, at_once).await;
        assert!(r.ok && r.rtt_ms.is_some(), "{case}: {r:?}");
        assert_eq!((r.err, r.host_ms), (None, None), "{case}");
    }
}

/// An error of the network and a timeout give the same result with and without stamps, and the next
/// echo is not touched.
#[tokio::test]
async fn a_failed_echo_is_the_same_with_and_without_stamps() {
    let _keep = KeepOn::open().unwrap();
    let silent = UdpSocket::bind((V4, 0)).await.unwrap();
    let closed = UdpSocket::bind((V4, 0)).await.unwrap().local_addr().unwrap();
    let ask: [fn(&Socket) -> Stamps; 3] = [Stamps::ask, refused, |s| Stamps::ask_all(s).0];
    for ask in ask {
        for (peer, want) in [(silent.local_addr().unwrap(), "timeout"), (closed, "refused")] {
            let sock = socket_to(peer);
            let stamps = ask(&sock);
            let deadline = deadline_after(Duration::from_millis(100));
            let case = format!("{stamps:?}");
            assert_eq!(echo_with(stamps, sock, PING, deadline, |p| p == PONG).await, ProbeResult::fail(want), "{case}");
        }
    }
    measured(V4, at_once).await;
}

/// The queue holds an ICMP error, then our stamp: the stamp is still found.
#[tokio::test]
async fn an_icmp_error_before_the_send_stamp_does_not_hide_it() {
    let closed = UdpSocket::bind((V4, 0)).await.unwrap().local_addr().unwrap();
    let sock = socket_to(closed);
    setsockopt(&sock, sockopt::Ipv4RecvErr, &true).unwrap();
    sock.send(PING).unwrap();
    let mut refused = None;
    for _ in 0..TRIES {
        refused = sock.take_error().unwrap();
        if refused.is_some() {
            break;
        }
        wait(Duration::from_millis(1)).await;
    }
    assert!(refused.is_some(), "the ICMP error is in the queue");
    let mut stamps = Stamps::ask(&sock);
    sock.send(PING).unwrap();
    let sock = UdpSocket::from_std(sock.into()).unwrap();
    assert!(stamps.sent(&sock).is_some());
}

/// Task 0668: an echo of the tick over UDP, and what it said beside the result.
async fn in_tick(sock: Socket, wait: Duration) -> Echoed {
    let at = EchoAt::new(EchoKind::Gw, 0, Default::default());
    echo_in_tick(sock, PING, deadline_after(wait), |p| p == PONG, at).await
}

/// The refusal of a real error queue: the port of a peer that is gone. The sender is this host.
#[tokio::test]
async fn an_echo_of_the_tick_says_who_refused_it() {
    let _keep = KeepOn::open().unwrap();
    for (ip, icmp_type, code) in [(V4, 3, 3), (V6, 1, 4)] {
        let closed = UdpSocket::bind((ip, 0)).await.unwrap().local_addr().unwrap();
        let r = in_tick(socket_to(closed), Duration::from_secs(2)).await;
        assert_eq!(r.asked, Some(Asked { errors: Ok(()), ttl: Ok(()) }), "{ip}");
        let refused = Some(ProbeRefusal { by: RefusedBy::Own, icmp_type, code });
        assert_eq!(r.result, ProbeResult { refused, ..ProbeResult::fail("refused") }, "{ip}");
        let silent = UdpSocket::bind((ip, 0)).await.unwrap();
        let r = in_tick(socket_to(silent.local_addr().unwrap()), Duration::from_millis(50)).await;
        assert_eq!(r.result, ProbeResult::fail("timeout"), "{ip}: nobody refused");
    }
}

/// H1 on a real queue: with the ICMP errors on, the host part is still there.
#[tokio::test]
async fn an_echo_of_the_tick_has_its_host_part() {
    let _keep = KeepOn::open().unwrap();
    for ip in [V4, V6] {
        let mut with_host = None;
        for _ in 0..TRIES {
            let r = echo_to(ip, |s| Stamps::ask_all(s).0, at_once).await;
            assert!(r.ok, "{r:?}");
            with_host = with_host.or(r.host_ms);
            if with_host.is_some() {
                break;
            }
            wait(Duration::from_millis(1)).await;
        }
        assert!(with_host.is_some(), "{ip}");
    }
}

/// H6: a socket whose kernel refuses the option (a pair of local sockets has no IP option) answers as before.
#[tokio::test]
async fn a_refused_option_does_not_change_the_probe() {
    let (ours, peer) = Socket::pair(Domain::UNIX, Type::DGRAM, None).unwrap();
    ours.set_nonblocking(true).unwrap();
    peer.send(PONG).unwrap();
    let r = in_tick(ours, Duration::from_secs(2)).await;
    assert!(matches!(r.asked, Some(Asked { errors: Err(_), ttl: Err(_) })), "{r:?}");
    assert!(r.result.ok && r.result.rtt_ms.is_some() && r.result.refused.is_none() && r.ttl.is_none(), "{r:?}");
}

/// V18: an answer to another echo is ignored and counted.
#[tokio::test]
async fn an_answer_to_another_echo_is_counted() {
    let before = WRONG_TOKENS.load(Ordering::Relaxed);
    let r = echo_to(V4, Stamps::ask, async |peer, to| {
        for _ in 0..3 {
            peer.send_to(b"another echo", to).await.unwrap();
        }
        at_once(peer, to).await;
    })
    .await;
    assert!(r.ok, "{r:?}");
    // The other tests of this process can count too.
    assert!(WRONG_TOKENS.load(Ordering::Relaxed) - before >= 3);
}

/// A peer on `ip` and the echo that it did not answer in time: the socket is still open.
async fn unanswered(ip: IpAddr) -> (UdpSocket, SocketAddr, Waiting) {
    let peer = UdpSocket::bind((ip, 0)).await.unwrap();
    let r = in_tick(socket_to(peer.local_addr().unwrap()), Duration::from_millis(30)).await;
    assert_eq!(r.result, ProbeResult::fail("timeout"));
    let (_, from) = peer.recv_from(&mut [0u8; 32]).await.unwrap();
    (peer, from, r.waiting.expect("an echo without an answer waits"))
}

/// Task 0668, A2: the answer after the time limit is late, not lost. Its RTT counts from the send, so it is over the
/// limit. A packet of another echo does not end the wait.
#[tokio::test]
async fn an_answer_after_the_time_limit_is_a_late_one() {
    for ip in [V4, V6] {
        let (peer, to, waiting) = unanswered(ip).await;
        let answer = async {
            wait(DELAY).await;
            peer.send_to(b"another echo", to).await.unwrap();
            at_once(peer, to).await;
        };
        let rtt = tokio::join!(waiting.answer(Duration::from_secs(3)), answer).0.expect("a late answer");
        assert!(rtt >= 30.0 + SEEN_MS, "{ip}: {rtt} ms");
    }
}

/// Review f4: an ICMP error in the late wait is no answer and does not end the wait. The error is one of the kernel: a
/// packet to the port of a peer that is gone. The peer then comes back and answers.
#[tokio::test]
async fn an_icmp_error_does_not_end_the_late_wait() {
    for ip in [V4, V6] {
        let (peer, to, waiting) = unanswered(ip).await;
        let at = peer.local_addr().unwrap();
        drop(peer);
        waiting.sock.send(PING).await.unwrap();
        let error = waiting.sock.ready(Interest::ERROR).await.unwrap();
        assert!(error.is_error(), "{ip}: the refusal is here before the answer");
        at_once(UdpSocket::bind(at).await.unwrap(), to).await;
        assert!(waiting.answer(Duration::from_secs(3)).await.is_some(), "{ip}");
    }
}

#[tokio::test]
async fn a_wait_ends_at_its_limit_or_after_a_sleep_of_the_host() {
    let (_peer, _, waiting) = unanswered(V4).await;
    assert_eq!(waiting.answer(Duration::from_millis(50)).await, None, "nobody answers");
    // The answer is here, but the host slept between the send and the answer.
    let (peer, to, waiting) = unanswered(V4).await;
    at_once(peer, to).await;
    let slept = Waiting { slept_ns: waiting.slept_ns + 1_000_000_000, ..waiting };
    assert_eq!(slept.answer(Duration::from_secs(3)).await, None);
}

/// A flood of packets of others ends the wait, so the answer behind it is not read.
#[tokio::test]
async fn a_flood_ends_the_wait() {
    let (peer, to, waiting) = unanswered(V4).await;
    for _ in 0..70 {
        peer.send_to(b"another echo", to).await.unwrap();
    }
    at_once(peer, to).await;
    assert_eq!(waiting.answer(Duration::from_secs(3)).await, None);
}

/// Task 0668, A3: the TTL of the answer, as the peer set it. The one of a packet of another echo is not taken.
#[tokio::test]
async fn an_echo_of_the_tick_has_the_ttl_of_its_answer() {
    for ip in [V4, V6] {
        let peer = UdpSocket::bind((ip, 0)).await.unwrap();
        let sock = socket_to(peer.local_addr().unwrap());
        let ttl = |n: u8| match ip {
            IpAddr::V4(_) => setsockopt(&peer, sockopt::Ipv4Ttl, &n.into()).unwrap(),
            IpAddr::V6(_) => setsockopt(&peer, sockopt::Ipv6Ttl, &n.into()).unwrap(),
        };
        let answered = async {
            let (_, from) = peer.recv_from(&mut [0u8; 32]).await.unwrap();
            ttl(99);
            peer.send_to(b"another echo", from).await.unwrap();
            ttl(57);
            peer.send_to(PONG, from).await.unwrap();
        };
        let r = tokio::join!(in_tick(sock, Duration::from_secs(2)), answered).0;
        assert!(r.result.ok, "{r:?}");
        assert_eq!(r.ttl, Some(57), "{ip}");
    }
}

/// Only an echo that left this host and has no answer waits: not an answered, a refused or an unsent one.
#[tokio::test]
async fn an_echo_that_ended_does_not_wait() {
    let peer = UdpSocket::bind((V4, 0)).await.unwrap();
    let sock = socket_to(peer.local_addr().unwrap());
    let answered = async {
        let (_, from) = peer.recv_from(&mut [0u8; 32]).await.unwrap();
        at_once(peer, from).await;
    };
    let r = tokio::join!(in_tick(sock, Duration::from_secs(2)), answered).0;
    assert!(r.result.ok && r.waiting.is_none(), "{r:?}");
    let closed = UdpSocket::bind((V4, 0)).await.unwrap().local_addr().unwrap();
    let r = in_tick(socket_to(closed), Duration::from_secs(2)).await;
    assert!(r.result.err.as_deref() == Some("refused") && r.waiting.is_none(), "{r:?}");
    let not_connected = Socket::new(Domain::IPV4, Type::DGRAM, None).unwrap();
    not_connected.set_nonblocking(true).unwrap();
    let r = in_tick(not_connected, Duration::from_secs(2)).await;
    assert!(!r.result.ok && r.waiting.is_none(), "{r:?}");
}

/// CPU time of this thread (ns) and the times it slept, from the kernel.
fn thread_cost() -> (u64, u64) {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap();
    let slept = status.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")).unwrap();
    (stat.split(' ').next().unwrap().parse().unwrap(), slept.trim().parse().unwrap())
}

/// The load of the stamps: the same echoes with and without them, in turns of 100. "Without" has one
/// refused option call, so the difference is one short call too small.
#[tokio::test]
#[ignore = "a measurement for a quiet host: cargo test --release -p lw-sense the_load -- --ignored --nocapture"]
async fn the_load_of_the_stamps() {
    const ECHOES: u64 = 10_000;
    let _keep = KeepOn::open().unwrap();
    measured(V4, at_once).await;
    let ask: [fn(&Socket) -> Stamps; 2] = [refused, Stamps::ask];
    let mut sum = [(0, 0, 0); 2];
    for _ in 0..ECHOES / 100 {
        for (ask, sum) in ask.iter().zip(&mut sum) {
            let before = thread_cost();
            for _ in 0..100 {
                let r = echo_to(V4, *ask, async |peer, to| {
                    wait(Duration::from_millis(1)).await;
                    at_once(peer, to).await;
                })
                .await;
                assert!(r.ok, "{r:?}");
                sum.2 += u64::from(r.host_ms.is_some());
            }
            let after = thread_cost();
            (sum.0, sum.1) = (sum.0 + after.0 - before.0, sum.1 + after.1 - before.1);
        }
    }
    for (name, (cpu_ns, slept, with_host)) in ["without", "with"].iter().zip(sum) {
        println!("{name}: {ECHOES} echoes, {} ns CPU per echo, {slept} waits, {with_host} with a host part", cpu_ns / ECHOES);
    }
}

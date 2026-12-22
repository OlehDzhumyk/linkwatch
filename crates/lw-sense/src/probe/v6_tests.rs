//! The IPv6 round with a fake socket factory that counts sends (task 0228 rejects a and c).

use super::*;
use crate::model::DnsAnswer;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How the fake answers each kind of probe.
#[derive(Clone, Copy)]
enum Answer {
    Ok,
    /// Sent, no reply.
    Timeout,
    /// Never left the host.
    Local(&'static str),
    /// Never returns: a stuck socket.
    Hang,
}

impl Answer {
    async fn result(self) -> ProbeResult {
        match self {
            Answer::Ok => ProbeResult::ok(12.0),
            Answer::Timeout => ProbeResult::fail("timeout"),
            Answer::Local(code) => ProbeResult::fail(code),
            Answer::Hang => std::future::pending::<ProbeResult>().await,
        }
    }
}

struct Fake {
    sends: AtomicUsize,
    gateway: Answer,
    internet: Answer,
}

impl Fake {
    fn new(gateway: Answer, internet: Answer) -> Self {
        Self { sends: AtomicUsize::new(0), gateway, internet }
    }
    fn sent(&self) -> usize {
        self.sends.load(Ordering::SeqCst)
    }
}

const GW6: Ipv6Addr = Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1);
const NET6: [Ipv6Addr; 2] = [Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1), Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 2)];
const DNS6: Ipv6Addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0x53);

impl Net6 for Fake {
    fn echo(&self, _: &str, dst: Ipv6Addr, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        self.sends.fetch_add(1, Ordering::SeqCst);
        if dst == GW6 { self.gateway.result() } else { self.internet.result() }
    }
    fn connect(&self, _: &str, _: SocketAddrV6, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        self.sends.fetch_add(1, Ordering::SeqCst);
        self.internet.result()
    }
    fn aaaa(&self, _: &str, _: Ipv6Addr, _: &str, _: Duration) -> impl Future<Output = Dns6Reply> + Send {
        self.sends.fetch_add(1, Ordering::SeqCst);
        let a = self.internet;
        async move {
            let result = a.result().await;
            let answer = result.ok.then_some(DnsAnswer::Ok);
            Dns6Reply { result, answer }
        }
    }
}

fn tcp6() -> [SocketAddrV6; 1] {
    [SocketAddrV6::new(NET6[0], 443, 0, 0)]
}

fn plan<'a>(tcp: &'a [SocketAddrV6]) -> Plan6<'a> {
    Plan6 {
        has_global: true,
        gateway6: Some(GW6),
        internet6: &NET6,
        tcp6: tcp,
        dns6: Some(DNS6),
        dns_name: "example.com",
        timeout: Duration::from_millis(300),
    }
}

/// Reject a: with `ipv6 = "off"` no IPv6 packet is sent; with `auto` every planned probe is sent.
#[tokio::test]
async fn off_sends_nothing() {
    let tcp = tcp6();
    let fake = Fake::new(Answer::Ok, Answer::Ok);
    assert_eq!(round(&fake, Ipv6Mode::Off, "eth0", &plan(&tcp)).await, None);
    assert_eq!(fake.sent(), 0, "ipv6 = off");
    let r = round(&fake, Ipv6Mode::Auto, "eth0", &plan(&tcp)).await.expect("measured");
    assert_eq!(fake.sent(), 5, "gateway, 2 internet, 1 TCP, 1 AAAA");
    assert_eq!((r.net6.len(), r.tcp6.len()), (2, 1));
    assert!(r.gw6.as_ref().is_some_and(|g| g.ok));
    assert_eq!(r.lost(), 0);
}

/// Hard case "no IPv6 at all": no global address or no target gives "not measured" and no send.
#[tokio::test]
async fn no_ipv6_sends_nothing() {
    let tcp = tcp6();
    let fake = Fake::new(Answer::Ok, Answer::Ok);
    let no_global = Plan6 { has_global: false, ..plan(&tcp) };
    assert_eq!(round(&fake, Ipv6Mode::Auto, "eth0", &no_global).await, None);
    let nothing = Plan6 { has_global: true, timeout: Duration::from_millis(300), ..Plan6::default() };
    assert_eq!(round(&fake, Ipv6Mode::Auto, "eth0", &nothing).await, None);
    assert_eq!(fake.sent(), 0);
}

/// Reject c (ADR 0012 rule 7): local send errors are not loss, and a round of only local errors is
/// "all local" (the tick is not measured for IPv6). Network timeouts are loss.
#[tokio::test]
async fn local_send_errors_are_not_loss() {
    let tcp = tcp6();
    for code in ["bind_failed", "send_failed", "permission", "socket_failed", "no_addr"] {
        let fake = Fake::new(Answer::Local(code), Answer::Local(code));
        let r = round(&fake, Ipv6Mode::Auto, "eth0", &plan(&tcp)).await.expect("measured");
        assert_eq!(r.lost(), 0, "{code} is not loss");
        assert!(r.all_local(), "{code}");
    }
    let fake = Fake::new(Answer::Timeout, Answer::Timeout);
    let r = round(&fake, Ipv6Mode::Auto, "eth0", &plan(&tcp)).await.expect("measured");
    assert_eq!(r.lost(), 5, "sent and not answered");
    assert!(!r.all_local());
}

/// Hard case: the IPv6 gateway answers and the IPv6 internet does not. The round keeps both facts.
#[tokio::test]
async fn gateway_answers_internet_does_not() {
    let tcp = tcp6();
    let fake = Fake::new(Answer::Ok, Answer::Timeout);
    let r = round(&fake, Ipv6Mode::Auto, "eth0", &plan(&tcp)).await.expect("measured");
    assert!(r.gw6.as_ref().is_some_and(|g| g.ok));
    assert!(r.net6.iter().all(|n| !n.ok));
    assert_eq!(r.lost(), 4, "2 internet, 1 TCP, 1 AAAA");
}

/// Invariant: a stuck IPv6 socket never holds the tick; the round ends at its limit as "not measured".
#[tokio::test]
async fn a_stuck_probe_ends_at_the_round_limit() {
    let tcp = tcp6();
    let p = Plan6 { timeout: Duration::from_millis(100), ..plan(&tcp) };
    let fake = Fake::new(Answer::Hang, Answer::Ok);
    // The guard is 600 times the limit: it only stops a test that would hang for ever.
    let r = tokio::time::timeout(Duration::from_secs(90), round(&fake, Ipv6Mode::Auto, "eth0", &p)).await;
    assert_eq!(r, Ok(None), "the round ends at its limit as \"not measured\", not as loss");
}

#[test]
fn loss_and_local_codes() {
    assert!(counts_as_loss(&ProbeResult::fail("timeout")));
    assert!(counts_as_loss(&ProbeResult::fail("unreachable")), "an ICMPv6 error from the network");
    assert!(!counts_as_loss(&ProbeResult::fail("bind_failed")));
    assert!(!counts_as_loss(&ProbeResult::ok(1.0)));
    assert!(!Round6::default().all_local(), "an empty round is not a local fault");
}

/// Review 0228 r1 f1, f2: an errno is local or loss by the stage where it came. EACCES at socket
/// open is the ping-socket permission (local); EACCES from `recv` is an ICMPv6 Destination
/// Unreachable (codes 1, 5, 6) from the network, and from a TCP `connect` a rejection after the
/// SYN left: both are loss. TCP errors after the SYN (reset, abort, protocol) are loss too.
/// POSIX numbers, so Unix.
#[cfg(unix)]
#[test]
fn socket_errors_by_stage() {
    use libc::*;
    let rows: &[(Stage, i32, bool)] = &[
        (Stage::Open, EACCES, false),
        (Stage::Open, EPERM, false),
        (Stage::Open, ENODEV, false),
        (Stage::Open, EAFNOSUPPORT, false),
        (Stage::Send, EPERM, false),
        (Stage::Send, EADDRNOTAVAIL, false),
        (Stage::Recv, EACCES, true),
        (Stage::Recv, EHOSTUNREACH, true),
        (Stage::Recv, ECONNREFUSED, true),
        (Stage::TcpConnect, EACCES, true),
        (Stage::TcpConnect, EPERM, true),
        (Stage::TcpConnect, ECONNRESET, true),
        (Stage::TcpConnect, ECONNABORTED, true),
        (Stage::TcpConnect, EPROTO, true),
        (Stage::TcpConnect, ETIMEDOUT, true),
        (Stage::TcpConnect, EHOSTUNREACH, true),
        (Stage::TcpConnect, EADDRNOTAVAIL, false),
        (Stage::TcpConnect, ENETDOWN, false),
    ];
    let mut wrong = Vec::new();
    for &(stage, errno, loss) in rows {
        let code = code_at(stage, &std::io::Error::from_raw_os_error(errno));
        if counts_as_loss(&ProbeResult::fail(code)) != loss {
            wrong.push(format!("{stage:?} errno {errno} -> {code}: loss {}", !loss));
        }
    }
    assert!(wrong.is_empty(), "rows with the wrong result: {wrong:#?}");
}

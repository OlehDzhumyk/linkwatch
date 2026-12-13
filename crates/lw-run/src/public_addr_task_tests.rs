//! When a path is asked for its public address, and what a round gives (task 0225). The requests
//! are fakes: no test sends a packet to a STUN server.

use super::*;
use std::cell::Cell;
use std::time::Duration;

const SALT: [u8; SALT_LEN] = [3; SALT_LEN];

fn server(n: u8) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::new(198, 51, 100, n), 3478)
}

fn seen(n: u8) -> SocketAddrV4 {
    SocketAddrV4::new(Ipv4Addr::new(8, 8, 4, n), 40_000)
}

fn block_on<T>(f: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)
}

/// Off by default: with no STUN server the task does not start, so no packet is sent.
#[test]
fn stun_is_off_without_a_server() {
    let mut cfg = config::Config::default();
    assert!(!wanted(&cfg));
    cfg.targets.stun = vec![SocketAddr::V4(server(1))];
    assert!(wanted(&cfg));
}

/// The state table of one path: a path that is down is not asked; it is asked at once when it
/// turns good (also the first time, and for a hot-added path, which starts with a new plan); then
/// every 5 min.
#[test]
fn a_path_is_asked_when_good_at_once_after_a_recovery_and_every_5_min() {
    let t0 = Instant::now();
    let at = |s: u64| t0 + Duration::from_secs(s);
    let mut p = PathPlan::new("eth0", SALT);
    let rows: [(u64, bool, bool, &str); 8] = [
        (0, false, false, "down at start: not asked"),
        (5, true, true, "first good look"),
        (10, true, false, "asked 5 s ago"),
        (304, true, false, "299 s after the request"),
        (305, true, true, "300 s after the request"),
        (310, false, false, "down: not asked"),
        (315, true, true, "good again: at once"),
        (320, true, false, "asked 5 s ago"),
    ];
    for (s, good, want, why) in rows {
        assert_eq!(p.due(at(s), good), want, "{s} s: {why}");
    }
}

/// No answer from any server: no event (and the task writes no sample, so never an outage).
#[test]
fn an_unanswered_request_gives_no_event() {
    let mut p = PathPlan::new("eth0", SALT);
    let asked = Cell::new(0);
    let ev = block_on(p.round(&[server(1), server(2)], None, |_| {
        asked.set(asked.get() + 1);
        async { Err("timeout") }
    }));
    assert_eq!(ev, None);
    assert_eq!(asked.get(), 2, "each server once");
}

/// The first answer of a run is an event; a silent first server is skipped for the next one.
#[test]
fn the_first_answer_is_an_event_and_the_same_address_is_not() {
    let mut p = PathPlan::new("wlo1", SALT);
    let ask = |s: SocketAddrV4| async move { if s == server(1) { Err("timeout") } else { Ok(seen(1)) } };
    let ev = block_on(p.round(&[server(1), server(2)], Some(Ipv4Addr::new(100, 64, 0, 1)), ask)).expect("first answer");
    assert_eq!((ev.iface.as_str(), ev.class), ("wlo1", PublicAddrClass::Cgnat));
    assert_eq!(block_on(p.round(&[server(1), server(2)], Some(Ipv4Addr::new(100, 64, 0, 1)), ask)), None);
}

/// A new address is asked again of the same server in the same round; it is an event only when the
/// second answer agrees.
#[test]
fn a_change_is_confirmed_by_a_second_request_to_the_same_server() {
    let mut p = PathPlan::new("eth0", SALT);
    assert!(block_on(p.round(&[server(1)], None, |_| async { Ok(seen(1)) })).is_some());
    let answers = Cell::new(0u8);
    // A new address, then the old one: no event.
    let flip = |_| {
        answers.set(answers.get() + 1);
        let n = if answers.get() == 1 { 2 } else { 1 };
        async move { Ok(seen(n)) }
    };
    assert_eq!(block_on(p.round(&[server(1)], None, flip)), None);
    assert_eq!(answers.get(), 2, "one re-probe");
    // A new address twice: one event.
    let ev = block_on(p.round(&[server(1)], None, |_| async { Ok(seen(2)) }));
    assert!(ev.is_some());
}

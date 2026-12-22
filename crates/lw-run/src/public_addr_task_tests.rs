//! When a path is asked for its public address, and what a round gives (task 0225). The requests
//! are fakes: no test sends a packet to a STUN server.

use super::*;
use std::cell::Cell;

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
/// turns good, but not sooner than 5 min after the last request (task 0598).
#[test]
fn a_path_is_asked_when_good_and_at_most_every_5_min() {
    let at = Duration::from_secs;
    let mut p = PathPlan::new("eth0", SALT);
    let rows: [(u64, bool, bool, &str); 10] = [
        (0, false, false, "down at start: not asked"),
        (5, true, true, "first good look"),
        (10, true, false, "asked 5 s ago"),
        (304, true, false, "299 s after the request"),
        (305, true, true, "300 s after the request"),
        (310, false, false, "down: not asked"),
        (315, true, false, "good again 10 s after the request: it waits"),
        (605, true, true, "300 s after the request"),
        (1000, false, false, "down for longer"),
        (1005, true, true, "good again: at once"),
    ];
    for (s, good, want, why) in rows {
        assert_eq!(p.due(at(s), good), want, "{s} s: {why}");
    }
}

/// Task 0598 (0536 f3): the requests that a path makes in 3 hours, looked at every 5 s.
fn request_times(good: fn(u64) -> bool, addr: fn(u64) -> u8) -> (Vec<u64>, Vec<u64>) {
    let mut p = PathPlan::new("eth0", SALT);
    let (mut asked, mut events) = (Vec::new(), Vec::new());
    for s in (0..3 * 3600).step_by(5) {
        if !p.due(Duration::from_secs(s), good(s)) {
            continue;
        }
        let net = Script { now: Duration::from_secs(s), ..Script::new(GLOBAL_HOP, move |_, _| Some(seen(addr(s)))) };
        if block_on(p.round(&[server(1)], &net)).is_some() {
            events.push(s);
        }
        asked.extend((0..net.asked.get()).map(|_| s));
    }
    (asked, events)
}

/// The largest number of requests in one hour.
fn most_in_an_hour(asked: &[u64]) -> usize {
    asked.iter().map(|t| asked.iter().filter(|u| (*t..t + 3600).contains(u)).count()).max().unwrap_or(0)
}

#[test]
fn a_server_gets_at_most_12_requests_of_a_path_in_an_hour() {
    /// The case, whether the path is good at a second, and the last byte of its address then.
    type Row = (&'static str, fn(u64) -> bool, fn(u64) -> u8);
    let rows: [Row; 3] = [
        ("a steady path", |_| true, |_| 1),
        ("a path that flaps every 5 s", |s| s % 10 == 0, |_| 1),
        ("a flap with a new address each time", |s| s % 10 == 0, |s| (s / 10 % 250) as u8),
    ];
    for (case, good, addr) in rows {
        let (asked, _) = request_times(good, addr);
        assert_eq!(most_in_an_hour(&asked), 12, "{case}: {asked:?}");
        // Requests 12 and 13: the 13th waits until the first one is an hour old.
        assert!(asked[11] < 3600 && asked[12] >= 3600, "{case}: {asked:?}");
    }
}

/// With no place for the second request, the next round confirms the change.
#[test]
fn a_change_in_a_full_hour_is_an_event_one_round_later() {
    let (_, events) = request_times(|_| true, |s| if s < 7200 { 1 } else { 2 });
    assert_eq!(events, [0, 7500]);
}

/// The outside of one path in a test: `mapped` gives the answer to each request (server, number of
/// the request from 1), `hop` is what a search on this path finds.
struct Script<F> {
    now: Duration,
    mapped: F,
    hop: Option<Ipv4Addr>,
    asked: Cell<u32>,
    searched: Cell<u32>,
}

impl<F: Fn(SocketAddrV4, u32) -> Option<SocketAddrV4>> Script<F> {
    fn new(hop: Option<Ipv4Addr>, mapped: F) -> Self {
        Self { now: Duration::ZERO, mapped, hop, asked: Cell::new(0), searched: Cell::new(0) }
    }
}

impl<F: Fn(SocketAddrV4, u32) -> Option<SocketAddrV4>> PathNet for Script<F> {
    fn now(&self) -> Duration {
        self.now
    }
    async fn ask(&self, server: SocketAddrV4) -> Result<SocketAddrV4, &'static str> {
        self.asked.set(self.asked.get() + 1);
        (self.mapped)(server, self.asked.get()).ok_or("timeout")
    }
    async fn find_hop(&self) -> Option<Ipv4Addr> {
        self.searched.set(self.searched.get() + 1);
        self.hop
    }
}

const CGNAT_HOP: Option<Ipv4Addr> = Some(Ipv4Addr::new(100, 64, 0, 1));
const GLOBAL_HOP: Option<Ipv4Addr> = Some(Ipv4Addr::new(8, 8, 0, 1));

fn class_of_round(p: &mut PathPlan, net: &impl PathNet) -> Option<PublicAddrClass> {
    block_on(p.round(&[server(1)], net)).map(|e| e.class)
}

/// No answer from any server: no event (and the task writes no sample, so never an outage).
#[test]
fn an_unanswered_request_gives_no_event() {
    let mut p = PathPlan::new("eth0", SALT);
    let net = Script::new(None, |_, _| None);
    assert_eq!(block_on(p.round(&[server(1), server(2)], &net)), None);
    assert_eq!((net.asked.get(), net.searched.get()), (2, 0), "each server once");
}

/// The first answer of a run is an event; a silent first server is skipped for the next one.
#[test]
fn the_first_answer_is_an_event_and_the_same_address_is_not() {
    let mut p = PathPlan::new("wlo1", SALT);
    let net = Script::new(CGNAT_HOP, |s, _| (s != server(1)).then(|| seen(1)));
    let ev = block_on(p.round(&[server(1), server(2)], &net)).expect("first answer");
    assert_eq!((ev.iface.as_str(), ev.class), ("wlo1", PublicAddrClass::Cgnat));
    assert_eq!(block_on(p.round(&[server(1), server(2)], &net)), None);
}

/// A new address is asked again of the same server in the same round; it is an event only when the
/// second answer agrees.
#[test]
fn a_change_is_confirmed_by_a_second_request_to_the_same_server() {
    let mut p = PathPlan::new("eth0", SALT);
    assert!(block_on(p.round(&[server(1)], &Script::new(None, |_, _| Some(seen(1))))).is_some());
    // A new address, then the old one: no event.
    let flip = Script::new(None, |_, n| Some(seen(if n == 1 { 2 } else { 1 })));
    assert_eq!(block_on(p.round(&[server(1)], &flip)), None);
    assert_eq!(flip.asked.get(), 2, "one re-probe");
    // A new address twice: one event.
    let ev = block_on(p.round(&[server(1)], &Script::new(None, |_, _| Some(seen(2)))));
    assert!(ev.is_some());
}

/// Task 0598 (0536 f1): wlo1 is behind a CGNAT, eth0 has another provider with a global hop. Each
/// path has the class of its own hop, also when the other path is gone.
#[test]
fn each_path_has_the_class_of_its_own_isp_hop() {
    let mut wifi = PathPlan::new("wlo1", SALT);
    let mut cable = PathPlan::new("eth0", SALT);
    let lte = Script::new(CGNAT_HOP, |_, _| Some(seen(1)));
    let fibre = Script::new(GLOBAL_HOP, |_, _| Some(seen(2)));
    assert_eq!(class_of_round(&mut cable, &fibre), Some(PublicAddrClass::Public));
    assert_eq!(class_of_round(&mut wifi, &lte), Some(PublicAddrClass::Cgnat));
    // eth0 goes: only wlo1 is asked, and its class does not change.
    assert_eq!(class_of_round(&mut wifi, &lte), None);
    assert_eq!(lte.searched.get(), 1, "one search for one address");
}

/// The hop belongs to one address. A failover to another provider with a silent hop is `unknown`,
/// never the `public` of the old provider; the old address has its hop again without a search.
#[test]
fn a_new_address_does_not_keep_the_hop_of_the_old_one() {
    let mut p = PathPlan::new("eth0", SALT);
    let mut round = |at_s: u64, hop, addr: u8| {
        let net = Script { now: Duration::from_secs(at_s), ..Script::new(hop, move |_, _| Some(seen(addr))) };
        (block_on(p.round(&[server(1)], &net)).map(|e| e.class), net.searched.get())
    };
    assert_eq!(round(0, GLOBAL_HOP, 1), (Some(PublicAddrClass::Public), 1));
    assert_eq!(round(300, None, 2), (Some(PublicAddrClass::Unknown), 1), "failover, the hop is silent");
    assert_eq!(round(600, CGNAT_HOP, 2), (None, 0), "no new search 300 s after the last one");
    assert_eq!(round(900, CGNAT_HOP, 2), (Some(PublicAddrClass::Cgnat), 1), "found after 600 s");
    assert_eq!(round(1200, None, 1), (Some(PublicAddrClass::Public), 0), "back on the first line");
}

/// `targets.isp_hop` names one hop and no path, so it counts only in a run with one path.
#[test]
fn the_hop_of_the_config_is_of_the_only_path() {
    let targets = config::Targets { isp_hop: GLOBAL_HOP.map(Into::into), ..Default::default() };
    assert_eq!(configured_hop(&targets, true), GLOBAL_HOP);
    assert_eq!(configured_hop(&targets, false), None);
}

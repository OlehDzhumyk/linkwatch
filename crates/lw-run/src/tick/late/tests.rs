//! The detail of the echoes of a tick (task 0668), without ping sockets: the CI container refuses them.

use super::super::*;
use super::keeper::Keeper;
use super::*;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{EchoKind, Link6, ProbeRefusal, ReaderState, RefusedBy, ReplyTtl};
use lw_sense::probe::late::{Asked, Hops};
use tokio::sync::{mpsc, oneshot, watch};

const GW: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
const HOP: Ipv4Addr = Ipv4Addr::new(100, 64, 0, 1);

fn a6(s: &str) -> Ipv6Addr {
    s.parse().unwrap()
}

/// A refusal that the probe passed over: the result is `timeout`.
fn refused() -> ProbeResult {
    let refused = Some(ProbeRefusal { by: RefusedBy::Gateway, icmp_type: 3, code: 1 });
    ProbeResult { refused, ..ProbeResult::fail("timeout") }
}

/// Every echo of the tick is lost, with a refusal when `refuse`; the target and the hops of each are kept.
#[derive(Default)]
struct Refusing {
    refuse: bool,
    asked: Mutex<Vec<(IpAddr, EchoAt)>>,
}

impl Refusing {
    fn answer(&self, dst: IpAddr, at: EchoAt) -> ProbeResult {
        self.asked.lock().unwrap().push((dst, at));
        if self.refuse { refused() } else { ProbeResult::fail("timeout") }
    }
}

impl Echo4 for Refusing {
    async fn echo4(&self, _: &str, _: IpAddr, _: Duration) -> ProbeResult {
        panic!("each echo of the tick has its place")
    }
    async fn echo4_at(&self, _: &str, dst: IpAddr, _: Duration, at: EchoAt) -> ProbeResult {
        self.answer(dst, at)
    }
}

impl Net6 for Refusing {
    async fn echo(&self, _: &str, _: Ipv6Addr, _: Duration) -> ProbeResult {
        panic!("each echo of the tick has its place")
    }
    async fn echo_at(&self, _: &str, dst: Ipv6Addr, _: Duration, at: EchoAt) -> ProbeResult {
        self.answer(dst.into(), at)
    }
    async fn connect(&self, _: &str, _: SocketAddrV6, _: Duration) -> ProbeResult {
        ProbeResult::fail("timeout")
    }
    async fn aaaa(&self, _: &str, _: Ipv6Addr, _: &str, _: Duration) -> Dns6Reply {
        Dns6Reply { answer: None, result: ProbeResult::fail("timeout") }
    }
}

/// The sample of one tick of a path with IPv4 and IPv6.
async fn tick(net: &Refusing) -> Sample {
    let mut cfg = Config::default();
    cfg.targets.tcp = Vec::new();
    cfg.targets.internet = vec![Ipv4Addr::new(8, 8, 8, 8).into(), Ipv4Addr::new(9, 9, 9, 9).into()];
    cfg.targets.internet6 = vec![a6("2001:db8::53")];
    let gateway = Some(Ipv4Addr::new(192, 0, 2, 1));
    let v6 = Link6 { ipv6: Some(a6("2001:db8::10")), ipv6_dad_failed: false, gateway6: Some(a6("fe80::1")) };
    let link =
        LinkState { present: true, up: true, carrier: true, ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)), gateway, v6, ..Default::default() };
    let plan = TickPlan { isp: Some(HOP), do_tcp: false, timeout: Duration::from_millis(900), dns6_round: None };
    let it =
        IfaceTick { iface: "eth0".into(), role: IfaceRole::Ethernet, link: Some(link), traffic: Traffic::default(), dns: None, dns6: None };
    probe_iface(net, Arc::new(cfg), plan, it).await.s
}

/// I1 and H7: a refusal is in the sample of the gateway, the hop and the IPv6 gateway, and changes no result and no
/// state. The internet targets have one common result, which has no place for it before task 0669.
#[tokio::test]
async fn a_refusal_is_stored_and_changes_no_result() {
    let (with, without) = (Refusing { refuse: true, ..Default::default() }, Refusing::default());
    let (mut got, plain) = (tick(&with).await, tick(&without).await);
    for (name, r) in [("gw", &mut got.gw), ("isp", &mut got.isp), ("gw6", &mut got.v6.gw6)] {
        let r = r.as_mut().unwrap_or_else(|| panic!("{name} was asked"));
        assert_eq!(*r, refused(), "{name}");
        r.refused = None;
    }
    assert_eq!(serde_json::to_value(&got).unwrap(), serde_json::to_value(&plain).unwrap(), "nothing else changed");
}

/// Each echo knows its place, and the addresses that have a role on its path.
#[tokio::test]
async fn each_echo_knows_its_place_and_the_hops_of_its_family() {
    let net = Refusing::default();
    tick(&net).await;
    let v4 = Hops { gateway: Some(GW), isp_hop: Some(HOP.into()) };
    let v6 = Hops { gateway: Some(a6("fe80::1").into()), isp_hop: None };
    let mut asked = net.asked.into_inner().unwrap();
    asked.sort_by_key(|(dst, _)| *dst);
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    use EchoKind::*;
    let want = [
        (ip("8.8.8.8"), EchoAt { probe: Internet, index: 0, hops: v4 }),
        (ip("9.9.9.9"), EchoAt { probe: Internet, index: 1, hops: v4 }),
        (HOP.into(), EchoAt { probe: Isp, index: 0, hops: v4 }),
        (GW, EchoAt { probe: Gw, index: 0, hops: v4 }),
        (ip("2001:db8::53"), EchoAt { probe: Internet6, index: 0, hops: v6 }),
        (ip("fe80::1"), EchoAt { probe: Gw6, index: 0, hops: v6 }),
    ];
    assert_eq!(asked, want);
}

/// H6: the kernel that refuses an option is `failed` after three ticks; one socket without it is enough. Each option has
/// its own reader. A tick without an echo says nothing.
#[tokio::test]
async fn a_kernel_without_an_option_is_a_failed_reader() {
    let (yes, no) = (Ok(()), Err(ErrorKind::PermissionDenied));
    let (on, failed) = (Some(ReaderState::On), Some(ReaderState::Failed));
    let both = Some(Asked { errors: yes, ttl: yes });
    let rows = [
        ("all sockets have both", vec![both, None], (on, on)),
        ("the last socket has no errors", vec![both, Some(Asked { errors: no, ttl: yes })], (failed, on)),
        ("the first socket has no TTL", vec![Some(Asked { errors: yes, ttl: no }), both], (on, failed)),
        ("no echo was sent", vec![None], (None, None)),
    ];
    for (case, sockets, (errors, ttl)) in rows {
        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        let net = TickNet::default();
        for _ in 0..3 {
            for asked in &sockets {
                let e = Echoed { result: ProbeResult::ok(1.0), asked: *asked, ttl: None, waiting: None };
                assert_eq!(net.keep("eth0", GW, place(), e), ProbeResult::ok(1.0));
            }
            net.end_of_tick(&ctx);
        }
        let mut said = std::collections::BTreeMap::new();
        for e in events_so_far(&ctx, &mut feed).await {
            if let EventKind::ReaderState(e) = e {
                said.insert(e.reader, e.state);
            }
        }
        let here = |s: ReaderState| if s == ReaderState::Failed && !cfg!(target_os = "linux") { ReaderState::NotHere } else { s };
        let want = [(ReaderName::EchoErrors, errors), (ReaderName::EchoTtl, ttl)];
        for (reader, state) in want {
            assert_eq!(said.get(&reader).copied(), state.map(here), "{case}: {reader:?}");
        }
    }
}

fn place() -> EchoAt {
    EchoAt::new(EchoKind::Internet, 2, Hops::default())
}

fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap()
}

/// The late answer of the tick `tick` on the path `iface`.
fn reply(iface: &str, tick: i64) -> LateReply {
    LateReply { iface: iface.into(), probe: EchoKind::Internet, index: 2, tick: at(tick), rtt_ms: 1500.0, left_out: None }
}

/// The late answers among the stored events.
async fn stored(ctx: &Ctx, feed: &mut tokio::sync::broadcast::Receiver<Arc<Envelope>>) -> Vec<LateReply> {
    let late = |e| if let EventKind::LateReply(l) = e { Some(l) } else { None };
    events_so_far(ctx, feed).await.into_iter().filter_map(late).collect()
}

/// A2: the event has the tick of the echo, not the tick in which the answer came. The tick does not wait for the answer.
#[tokio::test]
async fn a_late_answer_is_an_event_of_the_tick_that_sent_the_echo() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = TickNet::default();
    let wait_for = |of: oneshot::Receiver<f64>| net.said().wait_for("eth0", place(), async move { of.await.ok() });
    let ((answer, late), (silent, never)) = (oneshot::channel(), oneshot::channel());
    net.start_of_tick(at(0));
    wait_for(late);
    wait_for(never);
    net.end_of_tick(&ctx);
    assert_eq!(stored(&ctx, &mut feed).await, [], "no answer yet");
    net.start_of_tick(at(1));
    answer.send(1500.0).unwrap();
    drop(silent);
    tokio::task::yield_now().await; // The two waits end.
    net.end_of_tick(&ctx);
    assert_eq!(stored(&ctx, &mut feed).await, [reply("eth0", 0)]);
}

/// H3: three paths without any answer send 9 echoes a second each. 64 sockets wait, the rest is counted, and a wait that
/// ends gives its place back.
#[tokio::test]
async fn at_most_64_sockets_wait_and_the_rest_is_counted() {
    // Each wait has a clone of `socket`: the count of the clones is the count of the open sockets.
    let (socket, mut all_closed) = mpsc::channel::<()>(1);
    let open = || socket.strong_count() - 1;
    let net = TickNet::default();
    let before = LATE_UNWATCHED.load(Ordering::Relaxed);
    let unwatched = || LATE_UNWATCHED.load(Ordering::Relaxed) - before;
    // The waits of a tick end when the value that it gives is dropped.
    let tick = || {
        let (window, _) = watch::channel(());
        for _ in 0..3 * 9 {
            let (socket, mut end) = (socket.clone(), window.subscribe());
            net.said().wait_for("eth0", place(), async move {
                let _ = end.changed().await;
                drop(socket);
                None
            });
        }
        window
    };
    let first = tick();
    assert_eq!((open(), unwatched()), (27, 0));
    let _second = tick();
    assert_eq!((open(), unwatched()), (54, 0));
    let _third = tick();
    assert_eq!((open(), unwatched()), (64, 17));
    drop(first);
    while open() > 64 - 27 {
        tokio::task::yield_now().await;
    }
    let _fourth = tick();
    assert_eq!((open(), unwatched()), (64, 17), "the waits of the first tick gave their places back");
    // I3, H4: the end of the loop (a stop, a new session) ends each wait at once.
    drop(net);
    drop(socket);
    let closed = tokio::time::timeout(Duration::from_secs(5), all_closed.recv()).await;
    assert_eq!(closed, Ok(None), "no socket is left");
}

/// The rate bound: 60 events of a path, then 1 in 10 s with the count of the others. Another path has its own bound.
#[test]
fn the_bound_counts_what_it_leaves_out_and_each_path_has_its_own() {
    const S: u64 = 1_000_000_000;
    let mut k = Keeper::default();
    let start = 1_000 * S;
    let mut out = Vec::new();
    for i in 0..90 {
        out.extend(k.late(reply("wlo1", i), start + i as u64 * S / 10));
    }
    assert_eq!(out.len(), 60, "9 s: the burst");
    assert!(k.late(reply("eth0", 0), start + 9 * S).is_some(), "the other path has its own bound");
    let next = k.late(reply("wlo1", 90), start + 16 * S);
    assert_eq!(next, Some(EventKind::LateReply(LateReply { left_out: Some(30), ..reply("wlo1", 90) })));
    // The answers stop: the last one that was left out is stored later with the count of the others.
    for i in 91..94 {
        assert_eq!(k.late(reply("wlo1", i), start + 17 * S), None);
    }
    assert_eq!(k.due(start + 76 * S), []);
    let held = |left_out| [EventKind::LateReply(LateReply { left_out, ..reply("wlo1", 93) })];
    assert_eq!(k.due(start + 77 * S), held(Some(2)));
    assert_eq!((k.due(start + 200 * S), k.flush()), (vec![], vec![]), "one time");
}

/// The end of the run stores the answer that the bound held, with the count.
#[tokio::test]
async fn the_end_of_the_run_stores_the_held_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = TickNet::default();
    net.said().replies = (0..61).map(|i| reply("eth0", i)).collect();
    net.end_of_run(&ctx);
    let got = stored(&ctx, &mut feed).await;
    assert_eq!((got.len(), got.last()), (61, Some(&reply("eth0", 60))));
}

fn ttl_of(iface: &str, probe: EchoKind, index: usize, from: IpAddr, ttl: u8) -> Arrived {
    Arrived { iface: iface.into(), at: EchoAt::new(probe, index, Hops::default()), from, tick: at(0), ttl }
}

/// H5: three equal values in sequence that differ from the stored one give one event.
#[test]
fn a_ttl_is_stored_after_three_equal_values() {
    let run = |ttls: &[u8]| {
        let mut k = Keeper::default();
        let step = |ttl: &u8| k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, GW, *ttl), 0);
        let of = |e| if let EventKind::ReplyTtl(t) = e { (t.before, t.ttl) } else { panic!("{e:?}") };
        ttls.iter().filter_map(step).map(of).collect::<Vec<_>>()
    };
    assert_eq!(run(&[64, 64]), []);
    assert_eq!(run(&[64; 9]), [(None, 64)], "one event, not one per answer");
    assert_eq!(run(&[64, 63, 64, 63, 64, 63, 64, 63]), [], "two routes in turn");
    assert_eq!(run(&[64, 64, 64, 63, 64, 63, 64, 63, 63]), [(None, 64)]);
    assert_eq!(run(&[64, 64, 64, 63, 63, 64, 63, 63, 63, 63]), [(None, 64), (Some(64), 63)]);
    assert_eq!(run(&[64, 64, 64, 63, 63, 62, 62, 62, 64, 64, 64]), [(None, 64), (Some(64), 62), (Some(62), 64)]);
}

/// H5: each target of each path has its own value, and a new address starts again.
#[test]
fn each_target_has_its_own_ttl() {
    let mut k = Keeper::default();
    let other: IpAddr = HOP.into();
    let targets = [
        ("eth0", EchoKind::Internet, 0, GW, 57),
        ("eth0", EchoKind::Internet, 1, GW, 58),
        ("eth0", EchoKind::Internet6, 0, GW, 59),
        ("wlo1", EchoKind::Internet, 0, GW, 60),
    ];
    let mut round = |targets: &[(&str, EchoKind, usize, IpAddr, u8)]| {
        let mut out = Vec::new();
        for _ in 0..3 {
            for (iface, probe, index, from, ttl) in targets {
                out.extend(k.ttl(&ttl_of(iface, *probe, *index, *from, *ttl), 0));
            }
        }
        let of = |e| if let EventKind::ReplyTtl(t) = e { (t.iface, t.probe, t.index, t.before, t.ttl) } else { panic!("{e:?}") };
        out.into_iter().map(of).collect::<Vec<_>>()
    };
    let want = targets.map(|(iface, probe, index, _, ttl)| (iface.to_string(), probe, u32::try_from(index).unwrap(), None, ttl));
    assert_eq!(round(&targets), want);
    let moved = [("eth0", EchoKind::Internet, 0, other, 57)];
    assert_eq!(round(&moved), [("eth0".to_string(), EchoKind::Internet, 0, None, 57)], "another address");
}

/// Both events have one bound. A change of the TTL that it leaves out is not forgotten: it comes when there is a place.
#[test]
fn a_ttl_that_the_bound_left_out_comes_later() {
    const S: u64 = 1_000_000_000;
    let mut k = Keeper::default();
    let start = 1_000 * S;
    for i in 0..60 {
        assert!(k.late(reply("eth0", i), start).is_some());
    }
    let mut ttl = |at| k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, GW, 64), at);
    assert_eq!([start, start, start].map(&mut ttl), [None, None, None]);
    let later = start + 11 * S;
    let want = ReplyTtl { iface: "eth0".into(), probe: EchoKind::Gw, index: 0, tick: at(0), ttl: 64, before: None, left_out: Some(1) };
    assert_eq!([later, later, later].map(ttl), [None, None, Some(EventKind::ReplyTtl(want))]);
}

/// Review f1: the run stops after a change of the TTL that the bound left out, and no late answer is held.
#[tokio::test]
async fn the_end_of_the_run_stores_the_held_change_of_the_ttl() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = TickNet::default();
    net.said().replies = (0..60).map(|i| reply("eth0", i)).collect();
    net.end_of_tick(&ctx);
    assert_eq!(stored(&ctx, &mut feed).await.len(), 60, "the burst");
    for n in 7..10 {
        net.start_of_tick(at(n));
        net.keep("eth0", GW, place(), Echoed { result: ProbeResult::ok(1.0), asked: None, ttl: Some(63), waiting: None });
        net.end_of_tick(&ctx);
    }
    assert_eq!(events_so_far(&ctx, &mut feed).await, [], "over the bound");
    net.end_of_run(&ctx);
    let want = ReplyTtl { iface: "eth0".into(), probe: EchoKind::Internet, index: 2, tick: at(7), ttl: 63, before: None, left_out: None };
    assert_eq!(events_so_far(&ctx, &mut feed).await, [EventKind::ReplyTtl(want)]);
}

/// Review f1: the TTL goes back after a change that the bound left out, and no other event comes. The change is stored
/// when its count is due, and the way back is a change too.
#[test]
fn a_held_change_of_the_ttl_is_stored_when_the_ttl_goes_back() {
    const S: u64 = 1_000_000_000;
    let start = 1_000 * S;
    let event = |ttl, before, left_out| {
        EventKind::ReplyTtl(ReplyTtl { iface: "eth0".into(), probe: EchoKind::Gw, index: 0, tick: at(0), ttl, before, left_out })
    };
    let three = |k: &mut Keeper, ttl, at| [0; 3].map(|_| k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, GW, ttl), at));
    // The path stored 64 and has no place left. The change to 63 is refused.
    let full = || {
        let mut k = Keeper::default();
        assert_eq!(three(&mut k, 64, start), [None, None, Some(event(64, None, None))]);
        assert_eq!((0..59).filter_map(|i| k.late(reply("eth0", i), start)).count(), 59);
        assert_eq!(three(&mut k, 63, start), [None, None, None]);
        k
    };
    let mut k = full();
    assert_eq!(three(&mut k, 64, start + S), [None, None, None]);
    assert_eq!(k.due(start + 59 * S), []);
    assert_eq!(k.due(start + 60 * S), [event(63, Some(64), None)]);
    assert_eq!(three(&mut k, 64, start + 61 * S), [None, None, Some(event(64, Some(63), None))]);
    assert_eq!(k.flush(), [], "one time");
    // Both kinds are refused, in both orders: the last one is stored, with the count of the other one.
    let mut k = full();
    assert_eq!(k.late(reply("eth0", 60), start), None);
    let late = EventKind::LateReply(LateReply { left_out: Some(1), ..reply("eth0", 60) });
    assert_eq!(k.flush(), [late, event(63, Some(64), None)], "and the TTL at the stop");
    let mut k = Keeper::default();
    assert_eq!((0..61).filter_map(|i| k.late(reply("eth0", i), start)).count(), 60);
    assert_eq!(three(&mut k, 63, start), [None, None, None]);
    assert_eq!(k.flush(), [event(63, None, Some(1))]);
}

/// The events of a gateway whose TTL in second n is `ttls[n]`, on a path that has a place for the first event only; the
/// last list: what the stop stores.
fn ttls_over_the_bound(ttls: &[u8]) -> (Vec<EventKind>, Vec<EventKind>) {
    const S: u64 = 1_000_000_000;
    let (mut k, mut run) = (Keeper::default(), Vec::new());
    assert_eq!((0..59).filter_map(|i| k.late(reply("eth0", i), 0)).count(), 59);
    for (n, ttl) in (0..).zip(ttls) {
        let now = n as u64 * S / 100; // No new place comes in the test.
        run.extend(k.due(now));
        run.extend(k.ttl(&Arrived { tick: at(n), ..ttl_of("eth0", EchoKind::Gw, 0, GW, *ttl) }, now));
    }
    (run, k.flush())
}

/// Review 2 f1: 64, then 63 for 3 s, then 64 for 47 s, then the stop. The change has its own tick, and the last event has the
/// TTL at the end.
#[test]
fn the_last_event_of_a_target_has_its_ttl_at_the_stop() {
    let event = |tick, ttl, before| {
        EventKind::ReplyTtl(ReplyTtl { iface: "eth0".into(), probe: EchoKind::Gw, index: 0, tick: at(tick), ttl, before, left_out: None })
    };
    let first = event(0, 64, None);
    let back = [[64; 10].as_slice(), &[63; 3], &[64; 47]].concat();
    assert_eq!(ttls_over_the_bound(&back), (vec![first.clone()], vec![event(10, 63, Some(64)), event(13, 64, Some(63))]));
    // A value that did not come three times in sequence is not a state.
    let short = [[64; 10].as_slice(), &[63; 2]].concat();
    assert_eq!(ttls_over_the_bound(&short), (vec![first.clone()], vec![]));
    // A change that stays is stored one time, with the tick of its first answer and not of its last try.
    let stays = [[64; 10].as_slice(), &[63; 9]].concat();
    let (run, end) = ttls_over_the_bound(&stays);
    let EventKind::ReplyTtl(last) = &end[0] else { panic!("{end:?}") };
    assert_eq!((run, end.len(), last.tick, last.ttl, last.left_out), (vec![first], 1, at(10), 63, Some(2)));
}

/// Review 2 f1: each target gets its last event at the stop, also when the bound held an event of another target.
#[test]
fn the_stop_stores_the_last_ttl_of_each_target() {
    let mut k = Keeper::default();
    assert_eq!((0..60).filter_map(|i| k.late(reply("eth0", i), 0)).count(), 60);
    for index in [0, 1, 2] {
        for _ in 0..3 {
            assert_eq!(k.ttl(&ttl_of("eth0", EchoKind::Internet, index, GW, 57), 0), None);
        }
    }
    let of = |e| if let EventKind::ReplyTtl(t) = e { (t.index, t.ttl, t.left_out) } else { panic!("{e:?}") };
    assert_eq!(k.flush().into_iter().map(of).collect::<Vec<_>>(), [(2, 57, Some(2)), (0, 57, None), (1, 57, None)]);
    assert_eq!(k.flush(), [], "one time");
}

/// A held change of an address that the target no longer has is stored, and says nothing about the new address.
#[test]
fn a_held_change_of_an_old_address_does_not_touch_the_new_one() {
    let mut k = Keeper::default();
    assert_eq!((0..60).filter_map(|i| k.late(reply("eth0", i), 0)).count(), 60);
    assert_eq!([0; 3].map(|_| k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, GW, 63), 0)), [None, None, None]);
    assert_eq!(k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, HOP.into(), 63), 0), None);
    let of = |e: &EventKind| if let EventKind::ReplyTtl(t) = e { (t.before, t.ttl) } else { panic!("{e:?}") };
    let later = 100_000_000_000;
    assert_eq!(k.due(later).iter().map(of).collect::<Vec<_>>(), [(None, 63)], "of the old address");
    let new = [0; 2].map(|_| k.ttl(&ttl_of("eth0", EchoKind::Gw, 0, HOP.into(), 63), later));
    assert_eq!(new.iter().flatten().map(of).collect::<Vec<_>>(), [(None, 63)], "of the new address");
}

/// The TTL of an answer goes from the echo to the session.
#[tokio::test]
async fn the_ttl_of_three_ticks_is_an_event() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = TickNet::default();
    for n in 7..10 {
        net.start_of_tick(at(n));
        net.keep("eth0", GW, place(), Echoed { result: ProbeResult::ok(1.0), asked: None, ttl: Some(63), waiting: None });
        net.end_of_tick(&ctx);
    }
    let want = ReplyTtl { iface: "eth0".into(), probe: EchoKind::Internet, index: 2, tick: at(7), ttl: 63, before: None, left_out: None };
    assert_eq!(events_so_far(&ctx, &mut feed).await, [EventKind::ReplyTtl(want)]);
}

/// Records the hooks that the tick loop calls. Each echo is answered at once.
#[derive(Default)]
struct Hooks {
    called: Mutex<Vec<&'static str>>,
    ticks: Mutex<Vec<DateTime<Utc>>>,
}

impl Echo4 for Hooks {
    async fn echo4(&self, _: &str, _: IpAddr, _: Duration) -> ProbeResult {
        self.called.lock().unwrap().push("echo");
        ProbeResult::ok(1.0)
    }
    fn start_of_tick(&self, at: DateTime<Utc>) {
        self.called.lock().unwrap().push("start");
        self.ticks.lock().unwrap().push(at);
    }
    fn end_of_tick(&self, _: &Ctx) {
        self.called.lock().unwrap().push("end");
    }
    fn end_of_run(&self, _: &Ctx) {
        self.called.lock().unwrap().push("stop");
    }
}

impl Net6 for Hooks {
    async fn echo(&self, _: &str, _: Ipv6Addr, _: Duration) -> ProbeResult {
        ProbeResult::fail("timeout")
    }
    async fn connect(&self, _: &str, _: SocketAddrV6, _: Duration) -> ProbeResult {
        ProbeResult::fail("timeout")
    }
    async fn aaaa(&self, _: &str, _: Ipv6Addr, _: &str, _: Duration) -> Dns6Reply {
        Dns6Reply { answer: None, result: ProbeResult::fail("timeout") }
    }
}

/// A config with one probe: an echo to this host.
fn one_echo() -> Config {
    let mut cfg = Config::default();
    cfg.targets.gateway = None;
    cfg.targets.internet = vec![Ipv4Addr::LOCALHOST.into()];
    cfg.targets.internet6 = Vec::new();
    cfg.targets.tcp = Vec::new();
    cfg.targets.dns_servers = Vec::new();
    cfg.targets.isp_hop_auto = false;
    cfg.intervals.probe_ms = 200;
    cfg.intervals.probe_timeout_ms = 100;
    cfg
}

/// The time of the first sample of `n` on the feed.
async fn sample_times(feed: &mut tokio::sync::broadcast::Receiver<Arc<Envelope>>, n: usize) -> Vec<DateTime<Utc>> {
    let mut times = Vec::new();
    while times.len() < n {
        if let crate::model::Record::Sample(s) = &feed.recv().await.unwrap().rec {
            times.push(s.t.unwrap());
        }
    }
    times
}

/// Review f2: the tick loop calls the hooks around the echoes of each tick, with the time of its samples, and at the stop.
#[tokio::test]
async fn the_tick_loop_calls_the_hooks() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(dir.path(), &["lo"], one_echo()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = Hooks::default();
    let summary = Arc::new(Mutex::new(crate::Summary::default()));
    let two_ticks = async {
        let times = sample_times(&mut feed, 2).await;
        stop.send(true).unwrap();
        times
    };
    let (run, times) = tokio::join!(tick_loop_on(&net, ctx.clone(), summary), two_ticks);
    run.unwrap();
    let (called, ticks) = (net.called.into_inner().unwrap(), net.ticks.into_inner().unwrap());
    assert_eq!(ticks[..2], times, "the time of a tick is that of its sample");
    let (last, rounds) = called.split_last().unwrap();
    assert_eq!(*last, "stop");
    assert!(rounds.len() >= 6 && rounds.chunks(3).all(|c| c == ["start", "echo", "end"]), "{called:?}");
}

/// Review f2: the run itself uses the sockets that keep the detail. Its real start point says if the kernel gives the
/// ICMP errors: `on` where this host may send an echo, `failed` where it may not (the CI container).
#[cfg(target_os = "linux")]
#[tokio::test]
async fn the_run_reads_the_detail_of_its_echoes() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(dir.path(), &["lo"], one_echo()).await;
    let mut feed = ctx.live.feed.subscribe();
    let summary = Arc::new(Mutex::new(crate::Summary::default()));
    let said = async {
        let mut said = std::collections::BTreeMap::new();
        while said.len() < 2 {
            if let crate::model::Record::Event(EventKind::ReaderState(e)) = &feed.recv().await.unwrap().rec
                && matches!(e.reader, ReaderName::EchoErrors | ReaderName::EchoTtl)
            {
                said.insert(e.reader, (e.state, e.why));
            }
        }
        said
    };
    let run = tokio::spawn(tick_loop(ctx.clone(), summary));
    let said = tokio::time::timeout(Duration::from_secs(10), said).await.expect("the run says nothing about its echoes");
    stop.send(true).unwrap();
    run.await.unwrap().unwrap();
    let states = [(ReaderState::On, None), (ReaderState::Failed, Some(crate::model::ReaderWhy::Permission))];
    assert!(said.values().all(|s| states.contains(s)), "{said:?}");
}

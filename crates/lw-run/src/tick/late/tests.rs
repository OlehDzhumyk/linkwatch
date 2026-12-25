//! The detail of the echoes of a tick (task 0668), without ping sockets: the CI container refuses them.

use super::super::*;
use super::keeper::Keeper;
use super::*;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{EchoKind, Link6, ProbeRefusal, ReaderState, RefusedBy};
use lw_sense::probe::late::Hops;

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

/// H6: the kernel that refuses the option is `failed` after three ticks; one socket without it is enough. A tick
/// without an echo says nothing.
#[tokio::test]
async fn a_kernel_without_the_error_queue_is_a_failed_reader() {
    let no: Option<Result<(), ErrorKind>> = Some(Err(ErrorKind::PermissionDenied));
    let rows = [
        ("all sockets have it", vec![Some(Ok(())), None], Some(ReaderState::On)),
        ("the last socket does not", vec![Some(Ok(())), no], Some(ReaderState::Failed)),
        ("the first socket does not", vec![no, Some(Ok(()))], Some(ReaderState::Failed)),
        ("no echo was sent", vec![None], None),
    ];
    for (case, sockets, want) in rows {
        let dir = tempfile::tempdir().unwrap();
        let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
        let mut feed = ctx.live.feed.subscribe();
        let net = TickNet::default();
        for _ in 0..3 {
            for errors in &sockets {
                assert_eq!(
                    net.keep("eth0", place(), Echoed { result: ProbeResult::ok(1.0), errors: *errors, waiting: None }),
                    ProbeResult::ok(1.0)
                );
            }
            net.end_of_tick(&ctx);
        }
        let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.state)) } else { None };
        let said: Vec<_> = events_so_far(&ctx, &mut feed).await.into_iter().filter_map(state).collect();
        let want = if cfg!(target_os = "linux") { want } else { want.map(|s| if s == ReaderState::On { s } else { ReaderState::NotHere }) };
        assert_eq!(said.last().copied(), want.map(|s| (ReaderName::EchoErrors, s)), "{case}: {said:?}");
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
#[tokio::test(start_paused = true)]
async fn a_late_answer_is_an_event_of_the_tick_that_sent_the_echo() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = ctx_on(dir.path(), &["eth0"], Config::default()).await;
    let mut feed = ctx.live.feed.subscribe();
    let net = TickNet::default();
    let after = |ms: u64, rtt: Option<f64>| async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        rtt
    };
    net.start_of_tick(at(0));
    net.said().wait_for("eth0", place(), after(1500, Some(1500.0)));
    net.said().wait_for("eth0", place(), after(3000, None));
    net.end_of_tick(&ctx);
    assert_eq!(stored(&ctx, &mut feed).await, [], "no answer yet");
    net.start_of_tick(at(1));
    tokio::time::sleep(Duration::from_millis(1600)).await;
    net.end_of_tick(&ctx);
    assert_eq!(stored(&ctx, &mut feed).await, [reply("eth0", 0)]);
}

/// H3: three paths without any answer send 9 echoes a second each. 64 sockets wait, the rest is counted, and a wait that
/// ends gives its place back.
#[tokio::test(start_paused = true)]
async fn at_most_64_sockets_wait_and_the_rest_is_counted() {
    /// Counts the waits that are open now.
    struct Open(Arc<AtomicU64>);
    impl Drop for Open {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let (open, net) = (Arc::new(AtomicU64::new(0)), TickNet::default());
    let before = LATE_UNWATCHED.load(Ordering::Relaxed);
    let sent_of_a_tick = 3 * 9;
    let tick = || {
        for _ in 0..sent_of_a_tick {
            open.fetch_add(1, Ordering::Relaxed);
            let socket = Open(open.clone());
            net.said().wait_for("eth0", place(), async move {
                tokio::time::sleep(LATE_WINDOW).await;
                drop(socket);
                None
            });
        }
    };
    let mut seen = Vec::new();
    for _ in 0..3 {
        tick();
        seen.push((open.load(Ordering::Relaxed), LATE_UNWATCHED.load(Ordering::Relaxed) - before));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(seen, [(27, 0), (54, 0), (64, 17)]);
    tokio::time::sleep(Duration::from_millis(100)).await;
    tick();
    assert_eq!(LATE_UNWATCHED.load(Ordering::Relaxed) - before, 17, "the waits of the first tick ended");
    // I3, H4: the end of the loop (a stop, a new session) ends each wait at once.
    drop(net);
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(open.load(Ordering::Relaxed), 0, "no socket is left");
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

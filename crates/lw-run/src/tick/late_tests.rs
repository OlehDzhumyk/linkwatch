//! The detail of the echoes of a tick (task 0668), without ping sockets: the CI container refuses them.

use super::super::*;
use super::*;
use crate::fs_network_facts::{ctx_on, events_so_far};
use crate::model::{Link6, ProbeRefusal, ReaderState, RefusedBy};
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

/// Each echo knows the addresses that have a role on its path.
#[tokio::test]
async fn each_echo_knows_the_hops_of_its_family() {
    let net = Refusing::default();
    tick(&net).await;
    let v4 = Hops { gateway: Some(GW), isp_hop: Some(HOP.into()) };
    let v6 = Hops { gateway: Some(a6("fe80::1").into()), isp_hop: None };
    let mut asked = net.asked.into_inner().unwrap();
    asked.sort_by_key(|(dst, _)| *dst);
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let want = [(ip("8.8.8.8"), v4), (ip("9.9.9.9"), v4), (HOP.into(), v4), (GW, v4), (ip("2001:db8::53"), v6), (ip("fe80::1"), v6)];
    assert_eq!(asked.into_iter().map(|(dst, at)| (dst, at.hops)).collect::<Vec<_>>(), want);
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
                assert_eq!(net.keep(Echoed { result: ProbeResult::ok(1.0), errors: *errors }), ProbeResult::ok(1.0));
            }
            net.end_of_tick(&ctx);
        }
        let state = |e| if let EventKind::ReaderState(e) = e { Some((e.reader, e.state)) } else { None };
        let said: Vec<_> = events_so_far(&ctx, &mut feed).await.into_iter().filter_map(state).collect();
        let want = if cfg!(target_os = "linux") { want } else { want.map(|s| if s == ReaderState::On { s } else { ReaderState::NotHere }) };
        assert_eq!(said.last().copied(), want.map(|s| (ReaderName::EchoErrors, s)), "{case}: {said:?}");
    }
}

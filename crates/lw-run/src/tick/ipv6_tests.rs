//! The IPv6 round of a path in the tick (task 0462): the state table, the time limit and the hot
//! add, with a fake socket factory that records each send.

use super::super::{DnsPlan, TickPlan, probe_all};
use super::*;
use crate::fs_network_facts::ctx_on;
use lw_sense::probe::dns6::Dns6Reply;
use lw_sense::probe::v6::round_limit;
use std::net::SocketAddrV6;
use std::sync::Mutex as StdMutex;

/// How the fake answers: the IPv6 gateway, the internet targets, the AAAA query.
#[derive(Default)]
struct Fake6 {
    gw: Option<ProbeResult>,
    net: Option<ProbeResult>,
    dns: Option<ProbeResult>,
    /// The interface of every probe sent.
    sent: StdMutex<Vec<String>>,
}

impl Fake6 {
    fn answering(gw: ProbeResult, net: ProbeResult, dns: ProbeResult) -> Self {
        Self { gw: Some(gw), net: Some(net), dns: Some(dns), ..Self::default() }
    }
    fn send(&self, iface: &str, r: &Option<ProbeResult>) -> std::future::Ready<ProbeResult> {
        self.sent.lock().unwrap().push(iface.to_string());
        std::future::ready(r.clone().unwrap_or_else(|| ProbeResult::fail("timeout")))
    }
    fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
}

impl Net6 for Fake6 {
    fn echo(&self, iface: &str, dst: Ipv6Addr, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        self.send(iface, if dst.segments()[0] == 0xfe80 { &self.gw } else { &self.net })
    }
    fn connect(&self, iface: &str, _: SocketAddrV6, _: Duration) -> impl Future<Output = ProbeResult> + Send {
        self.send(iface, &self.net)
    }
    fn aaaa(&self, iface: &str, _: Ipv6Addr, _: &str, _: Duration) -> impl Future<Output = Dns6Reply> + Send {
        let r = self.send(iface, &self.dns).into_inner();
        std::future::ready(Dns6Reply { answer: r.ok.then_some(DnsAnswer::Ok), result: r })
    }
}

/// The IPv4 probes of these tests are real, as before the seam (they fail or answer by the host).
impl Echo4 for Fake6 {
    fn echo4(&self, iface: &str, dst: std::net::IpAddr, timeout: Duration) -> impl Future<Output = ProbeResult> + Send {
        lw_sense::probe::icmp::ping(iface, dst, timeout)
    }
}

fn a(s: &str) -> Ipv6Addr {
    s.parse().unwrap()
}

const TIMEOUT: Duration = Duration::from_millis(900);

fn plan() -> TickPlan {
    TickPlan { isp: None, do_tcp: false, timeout: TIMEOUT, dns6_round: Some(0) }
}

/// A link that is up, with the IPv4 address `v4` and the IPv6 part `v6`.
fn link(v4: bool, v6: Link6) -> LinkState {
    LinkState { present: true, up: true, carrier: true, ipv4: v4.then(|| Ipv4Addr::new(192, 0, 2, 5)), v6, ..LinkState::default() }
}

fn dual() -> Link6 {
    Link6 { ipv6: Some(a("2001:db8::10")), ipv6_dad_failed: false, gateway6: Some(a("fe80::1")) }
}

/// The IPv6 fields of one tick of the path `link` through the tick (`probe_all`), the IPv6 part
/// of the link state that the sample stores, and the number of probes sent. No IPv4 target, so
/// no IPv4 probe leaves the test host.
async fn tick6(mode: Ipv6Mode, link: &LinkState, net: &Fake6) -> (Sample6, Link6, usize) {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = config::Config::default();
    (cfg.targets.internet, cfg.targets.tcp, cfg.targets.ipv6) = (Vec::new(), Vec::new(), mode);
    let (ctx, _stop) = ctx_on(d.path(), &["lw6row0"], cfg).await;
    let l = link.clone();
    let mut track = LinkTrack::with_link_reader(Box::new(move |_, _| Some(l.clone())));
    let routers = Default::default();
    let mut ps = probe_all(&ctx, net, &ctx.ifaces.get(), &mut track, plan(), DnsPlan { round: None, routers: &routers }).await;
    let p = ps.pop().expect("one path");
    (p.s.v6, p.s.link.expect("a read link").v6, net.sent().len())
}

/// Task 0462 reject 3: an IPv6 round that never ends (a stalled target) gives the IPv4 sample
/// at the round limit, with the IPv6 part "not measured".
#[tokio::test(start_paused = true)]
async fn a_stalled_ipv6_round_never_holds_the_ipv4_sample() {
    let limit = round_limit(TIMEOUT);
    let joined = beside_v4(std::future::ready("ipv4 sample"), std::future::pending::<Option<Round6>>(), limit);
    // Virtual time: the guard is the limit and 1 ms.
    let r = tokio::time::timeout(limit + Duration::from_millis(1), joined).await;
    assert_eq!(r, Ok(("ipv4 sample", None)), "the IPv4 sample on time, IPv6 not measured");
}

/// (hard case, mode, link, answers, `state6`, `net6` as ok of total, probes sent).
type Row = (&'static str, Ipv6Mode, LinkState, Fake6, Option<PathState>, Option<(u8, u8)>, usize);

/// The state table of task 0462, tick side (ADR 0012 rules 3, 5, 7). Rows: (hard case, mode,
/// link, answers, `state6`, `net6` as ok of total, probes sent). 3 internet targets and one AAAA
/// query by default; the gateway is the fourth echo. The sample stores the IPv6 part of the link
/// as read, except under `ipv6 = "off"`: then none (review 0462 r1 f2).
#[tokio::test]
async fn ipv6_state_per_hard_case() {
    use PathState::*;
    let (ok, lost, local) = (ProbeResult::ok(5.0), ProbeResult::fail("timeout"), ProbeResult::fail("no_addr"));
    let all = |gw: &ProbeResult, net: &ProbeResult, dns: &ProbeResult| Fake6::answering(gw.clone(), net.clone(), dns.clone());
    let no_route = Link6 { gateway6: None, ..dual() };
    let dad = Link6 { ipv6: None, ipv6_dad_failed: true, ..dual() };
    let down = LinkState { carrier: false, ..link(true, dual()) };
    let rows: Vec<Row> = vec![
        (
            "no IPv6 on the link: measured, no_ip, no probe",
            Ipv6Mode::Auto,
            link(true, Link6::default()),
            Fake6::default(),
            Some(NoIp),
            None,
            0,
        ),
        ("DAD failed: observer fault, all absent, no probe", Ipv6Mode::Auto, link(true, dad), Fake6::default(), None, None, 0),
        ("IPv6 address, no default route: no_ip, no probe", Ipv6Mode::Auto, link(true, no_route), Fake6::default(), Some(NoIp), None, 0),
        ("ipv6 = off: all absent, no probe", Ipv6Mode::Off, link(true, dual()), Fake6::default(), None, None, 0),
        ("ipv6 = off, IPv6-only link: all absent, no probe", Ipv6Mode::Off, link(false, dual()), Fake6::default(), None, None, 0),
        ("link down: all absent, state says link_down", Ipv6Mode::Auto, down, Fake6::default(), None, None, 0),
        ("dual stack, all answer", Ipv6Mode::Auto, link(true, dual()), all(&ok, &ok, &ok), Some(Ok), Some((3, 3)), 5),
        (
            "NAT64-only network (no IPv4 address): the IPv6 round runs",
            Ipv6Mode::Auto,
            link(false, dual()),
            all(&ok, &ok, &ok),
            Some(Ok),
            Some((3, 3)),
            5,
        ),
        (
            "the gateway filters echo, the internet answers: ok",
            Ipv6Mode::Auto,
            link(true, dual()),
            all(&lost, &ok, &ok),
            Some(Ok),
            Some((3, 3)),
            5,
        ),
        (
            "the gateway answers, the internet does not",
            Ipv6Mode::Auto,
            link(true, dual()),
            all(&ok, &lost, &lost),
            Some(WanDown),
            Some((0, 3)),
            5,
        ),
        ("nothing answers", Ipv6Mode::Auto, link(true, dual()), all(&lost, &lost, &lost), Some(LanDown), Some((0, 3)), 5),
        (
            "the internet answers, the AAAA query does not",
            Ipv6Mode::Auto,
            link(true, dual()),
            all(&ok, &ok, &lost),
            Some(DnsDown),
            Some((3, 3)),
            5,
        ),
        (
            "every probe failed locally: not measured, not loss",
            Ipv6Mode::Auto,
            link(true, dual()),
            all(&local, &local, &local),
            None,
            None,
            5,
        ),
    ];
    let mut wrong = Vec::new();
    for (case, mode, l, net, state, net6, sends) in rows {
        let (s, link6, sent) = tick6(mode, &l, &net).await;
        let stored = if mode == Ipv6Mode::Off { Link6::default() } else { l.v6.clone() };
        let got = (s.state6, s.net6.as_ref().map(|m| (m.ok, m.of)), sent, link6);
        if got != (state, net6, sends, stored) {
            wrong.push(format!("{case}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Task 0628: an unread link does not say "no IPv6 address", so the IPv6 part is not measured.
#[test]
fn an_unread_link_is_not_no_ip() {
    let mut t = config::Config::default().targets;
    t.ipv6 = Ipv6Mode::Auto;
    let state = |l: Option<&LinkState>| match want(&t, l, plan(), None) {
        Want6::NotMeasured => "not measured",
        Want6::NoIp => "no_ip",
        Want6::Probe(..) => "probe",
    };
    assert_eq!([state(Some(&link(true, Link6::default()))), state(None)], ["no_ip", "not measured"]);
}

/// A probe with a local error never left the host: it is not in `of` and not a lost probe.
#[tokio::test]
async fn a_local_error_is_left_out_of_the_count() {
    let net = Fake6::answering(ProbeResult::fail("no_addr"), ProbeResult::ok(5.0), ProbeResult::fail("send_failed"));
    let (s, _, _) = tick6(Ipv6Mode::Auto, &link(true, dual()), &net).await;
    assert_eq!((s.gw6, s.dns6, s.state6), (None, None, Some(PathState::Ok)), "no gw6, no dns6, the internet answered");
}

/// Task 0462 reject 4: a path added by the hot add (task 0434) gets the IPv6 round in its first
/// tick, as the paths of the start do.
#[tokio::test]
async fn a_hot_added_path_gets_the_ipv6_round() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = config::Config::default();
    (cfg.targets.internet, cfg.targets.tcp) = (Vec::new(), Vec::new());
    let (ctx, _stop) = ctx_on(d.path(), &["lw6start0"], cfg).await;
    // IPv6 only: no IPv4 probe leaves the test host.
    let mut track = LinkTrack::with_link_reader(Box::new(|_, _| Some(link(false, dual()))));
    let net = Fake6::answering(ProbeResult::ok(1.0), ProbeResult::ok(2.0), ProbeResult::ok(3.0));
    let routers = Default::default();
    let mut tick = async |net: &Fake6| {
        let ps = probe_all(&ctx, net, &ctx.ifaces.get(), &mut track, plan(), DnsPlan { round: None, routers: &routers }).await;
        ps.into_iter().map(|p| (p.s.iface, p.s.v6.state6)).collect::<Vec<_>>()
    };
    assert_eq!(tick(&net).await, [("lw6start0".to_string(), Some(PathState::Ok))]);
    ctx.ifaces.add_new(vec![("lw6added0".into(), IfaceRole::Wifi)]);
    let after = Fake6::answering(ProbeResult::ok(1.0), ProbeResult::ok(2.0), ProbeResult::ok(3.0));
    let states = tick(&after).await;
    assert_eq!(states, [("lw6start0".to_string(), Some(PathState::Ok)), ("lw6added0".to_string(), Some(PathState::Ok))]);
    assert_eq!(after.sent().iter().filter(|i| *i == "lw6added0").count(), 5, "gateway, 3 targets, AAAA");
}

/// Task 0462 hard case "IPv6 DNS server only": the host's IPv6 server is asked; with none, the
/// public ones in turn by round. Each with its class (review 0462 r1 f3).
#[test]
fn the_aaaa_query_asks_the_host_server_else_the_public_ones() {
    assert_eq!(pick_dns6(vec![a("2001:db8::53")], 7), Some((a("2001:db8::53"), Dns6Class::Host)));
    let public: Vec<_> = (0..4).map(|r| pick_dns6(Vec::new(), r)).collect();
    assert_eq!(public, [0, 1, 2, 0].map(|i| Some((PUBLIC_DNS6[i], Dns6Class::Public))));
}

/// Review 0462 r1 f3 (ADR 0012 rule 6): the sample stores the class of the AAAA resolver, never
/// its address. No stored `dns6` (a local error): no class.
#[tokio::test]
async fn dns6_stores_the_resolver_class_not_its_address() {
    let (t, l, server) = (config::Config::default().targets, link(true, dual()), a("2001:db8::53"));
    let rows = [
        (Dns6Class::Host, ProbeResult::ok(3.0), (Some(true), Some(Dns6Class::Host))),
        (Dns6Class::Public, ProbeResult::fail("timeout"), (Some(false), Some(Dns6Class::Public))),
        (Dns6Class::Host, ProbeResult::fail("send_failed"), (None, None)),
    ];
    let mut wrong = Vec::new();
    for (class, dns, expect) in rows {
        let net = Fake6::answering(ProbeResult::ok(1.0), ProbeResult::ok(2.0), dns);
        let want = want(&t, Some(&l), plan(), Some((server, class)));
        let s = sample6(&want, round(&net, "eth0", &want).await);
        let json = serde_json::to_string(&s).unwrap();
        if (s.dns6.as_ref().map(|d| d.ok), s.dns6_class) != expect || json.contains(&server.to_string()) {
            wrong.push(format!("{class:?}: {json}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

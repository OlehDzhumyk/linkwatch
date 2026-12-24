//! Task 0500: an IPv4 probe that failed on the host is not loss, and a tick that it leaves
//! without an internet probe is recorded as `unknown`, not an outage (ADR 0012 rule 7).

use super::super::hop::{IspHop, classify_sample};
use super::super::probed_tests::empty_sample;
use super::super::*;
use crate::classify::PathClassifier;
use crate::config::Classify;
use crate::model::LinkState;
use lw_sense::probe::FD_LIMIT;
use lw_sense::probe::dns::DnsReply;
use lw_sense::probe::dns_set::Pick;

#[derive(Clone, Copy, Debug)]
enum R {
    /// An answer.
    O,
    /// Sent, no answer: loss.
    T,
    /// The socket could not open: the host ran out of file descriptors.
    F,
    /// The socket could not open for another local reason.
    S,
    /// No ping permission on the host (EACCES at the socket call).
    P,
}

fn res(r: R) -> ProbeResult {
    match r {
        R::O => ProbeResult::ok(10.0),
        R::T => ProbeResult::fail("timeout"),
        R::F => ProbeResult::fail(FD_LIMIT),
        R::S => ProbeResult::fail("socket_failed"),
        R::P => ProbeResult::fail("permission"),
    }
}

fn all(rs: &[R]) -> Vec<ProbeResult> {
    rs.iter().copied().map(res).collect()
}

struct Row {
    name: &'static str,
    gw: R,
    isp: Option<R>,
    net: &'static [R],
    tcp: Option<&'static [R]>,
    /// Expected: the instant state of the recorded sample, after a healthy tick (the gateway and
    /// the ISP hop answered in the run).
    state: PathState,
    /// Expected: the recorded gateway answer (`None`: not measured) and ISP hop answer.
    gw_ok: Option<bool>,
    isp_ok: Option<bool>,
    /// Expected: the recorded internet and TCP counts (ok, of).
    net_counts: (u8, u8),
    tcp_counts: Option<(u8, u8)>,
}

#[rustfmt::skip]
const ROWS: &[Row] = {
    use R::{F, O, S, T};
    &[
        Row { name: "every internet target fd_limit: unknown, no loss", gw: O, isp: None, net: &[F, F, F], tcp: None, state: PathState::Unknown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 0), tcp_counts: None },
        Row { name: "every internet target times out: loss", gw: O, isp: None, net: &[T, T, T], tcp: None, state: PathState::WanDown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 3), tcp_counts: None },
        Row { name: "one of three fd_limit, the others answer", gw: O, isp: None, net: &[F, O, O], tcp: None, state: PathState::Ok, gw_ok: Some(true), isp_ok: None, net_counts: (2, 2), tcp_counts: None },
        Row { name: "one fd_limit, the others time out: the two are loss", gw: O, isp: None, net: &[F, T, T], tcp: None, state: PathState::WanDown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 2), tcp_counts: None },
        Row { name: "socket_failed is local as fd_limit", gw: O, isp: None, net: &[S, S, S], tcp: None, state: PathState::Unknown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 0), tcp_counts: None },
        Row { name: "every TCP target fd_limit: no TCP loss", gw: O, isp: None, net: &[O, O, O], tcp: Some(&[F, F]), state: PathState::Ok, gw_ok: Some(true), isp_ok: None, net_counts: (3, 3), tcp_counts: None },
        Row { name: "a TCP timeout is loss", gw: O, isp: None, net: &[O, O, O], tcp: Some(&[T, T]), state: PathState::Ok, gw_ok: Some(true), isp_ok: None, net_counts: (3, 3), tcp_counts: Some((0, 2)) },
        Row { name: "internet fd_limit, TCP answers: measured by TCP", gw: O, isp: None, net: &[F, F, F], tcp: Some(&[O]), state: PathState::Ok, gw_ok: Some(true), isp_ok: None, net_counts: (0, 0), tcp_counts: Some((1, 1)) },
        Row { name: "internet fd_limit, TCP times out: TCP measures the loss", gw: O, isp: None, net: &[F, F, F], tcp: Some(&[T]), state: PathState::WanDown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 0), tcp_counts: Some((0, 1)) },
        Row { name: "gateway fd_limit, internet answers: gateway not measured", gw: F, isp: None, net: &[O, O, O], tcp: None, state: PathState::Ok, gw_ok: None, isp_ok: None, net_counts: (3, 3), tcp_counts: None },
        Row { name: "gateway fd_limit, internet times out: not LanDown", gw: F, isp: None, net: &[T, T, T], tcp: None, state: PathState::WanDown, gw_ok: None, isp_ok: None, net_counts: (0, 3), tcp_counts: None },
        Row { name: "gateway times out: loss", gw: T, isp: None, net: &[O, O, O], tcp: None, state: PathState::Ok, gw_ok: Some(false), isp_ok: None, net_counts: (3, 3), tcp_counts: None },
        Row { name: "ISP hop fd_limit, internet times out: hop not measured", gw: O, isp: Some(F), net: &[T, T, T], tcp: None, state: PathState::WanDown, gw_ok: Some(true), isp_ok: None, net_counts: (0, 3), tcp_counts: None },
        Row { name: "ISP hop times out: loss", gw: O, isp: Some(T), net: &[T, T, T], tcp: None, state: PathState::IspDown, gw_ok: Some(true), isp_ok: Some(false), net_counts: (0, 3), tcp_counts: None },
        Row { name: "every probe fd_limit", gw: F, isp: Some(F), net: &[F, F, F], tcp: Some(&[F]), state: PathState::Unknown, gw_ok: None, isp_ok: None, net_counts: (0, 0), tcp_counts: None },
        Row { name: "gateway times out, internet fd_limit: unknown", gw: T, isp: None, net: &[F, F, F], tcp: None, state: PathState::Unknown, gw_ok: Some(false), isp_ok: None, net_counts: (0, 0), tcp_counts: None },
        Row { name: "gateway and internet time out: LanDown", gw: T, isp: None, net: &[T, T, T], tcp: None, state: PathState::LanDown, gw_ok: Some(false), isp_ok: None, net_counts: (0, 3), tcp_counts: None },
    ]
};

/// A sample with a usable link: the probes of a tick reach the classifier.
fn linked_sample() -> Sample {
    let ip = |n| Some(Ipv4Addr::new(192, 0, 2, n));
    let link =
        LinkState { present: true, up: true, carrier: true, ipv4: ip(5), prefix_len: Some(24), gateway: ip(1), ..LinkState::default() };
    Sample { link: Some(link), ..empty_sample() }
}

/// The instant state of `s` after one healthy tick: the gateway and the ISP hop answered in the
/// run, so a gateway timeout is `LanDown` and a hop timeout is `IspDown`.
fn state_after_healthy_tick(s: &Sample) -> PathState {
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut c = PathClassifier::new(Classify { debounce_ticks: 3, window_ticks: 10, ..Classify::default() }, t0);
    let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
    let good = Answers { gw: Some(res(R::O)), isp: Some(res(R::O)), net: all(&[R::O, R::O, R::O]), tcp: None, dns: None };
    classify_sample(&mut c, &mut hop, &probed(linked_sample(), good).s, t0);
    classify_sample(&mut c, &mut hop, s, t0 + chrono::Duration::seconds(1)).0
}

#[test]
fn a_probe_that_failed_on_the_host_is_not_loss() {
    for r in ROWS {
        let a = Answers { gw: Some(res(r.gw)), isp: r.isp.map(res), net: all(r.net), tcp: r.tcp.map(all), dns: None };
        let p = probed(linked_sample(), a);
        let name = r.name;
        assert_eq!(state_after_healthy_tick(&p.s), r.state, "{name}: state");
        assert_eq!((p.s.net.ok, p.s.net.of), r.net_counts, "{name}: internet");
        assert_eq!(p.s.tcp.map(|t| (t.ok, t.of)), r.tcp_counts, "{name}: TCP");
        assert_eq!(p.s.gw.map(|g| g.ok), r.gw_ok, "{name}: gateway");
        assert_eq!(p.s.isp.map(|i| i.ok), r.isp_ok, "{name}: ISP hop");
    }
}

/// A DNS query whose socket failed on the host is not recorded (no DNS failure) and is no try of
/// the gateway as a resolver; a timeout is both.
#[test]
fn a_dns_query_that_failed_on_the_host_is_not_recorded() {
    let server = Ipv4Addr::new(192, 0, 2, 1);
    let ask = DnsAsk { pick: Pick { class: DnsClass::Router, server, used: true }, trial: false };
    for (name, reply, recorded) in [
        ("fd_limit", DnsReply { result: res(R::F), answer: None, a: vec![] }, false),
        ("socket_failed", DnsReply { result: res(R::S), answer: None, a: vec![] }, false),
        ("timeout", DnsReply { result: res(R::T), answer: Some(DnsAnswer::Timeout), a: vec![] }, true),
    ] {
        let a = Answers { gw: Some(res(R::O)), isp: None, net: all(&[R::O]), tcp: None, dns: Some((ask, reply)) };
        let p = probed(empty_sample(), a);
        assert_eq!(p.s.dns.is_some(), recorded, "{name}: DNS recorded");
        assert_eq!(p.router_try.is_some(), recorded, "{name}: router try");
    }
}

/// Review 0500 f1: a host without ping permission (every ICMP probe `permission`) with TCP on
/// every 5th tick, as the default config. A healthy line gives one state change (out of the
/// startup `unknown`), not a flicker through `unknown` every 5 s; TCP rounds that time out still
/// move the path to `wan_down` after `debounce_ticks` (3) measured bad ticks.
#[test]
fn a_host_without_ping_permission_gives_a_steady_state() {
    use R::{O, P, T};
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    // (name, the TCP answers of tick i, the expected state changes (tick, from, to)).
    type Tcp = fn(i64) -> R;
    type Changes = Vec<(i64, PathState, PathState)>;
    let rows: [(&str, Tcp, Changes); 2] = [
        ("healthy line", |_| O, vec![(0, PathState::Unknown, PathState::Ok)]),
        (
            "TCP times out after tick 0",
            |i| if i == 0 { O } else { T },
            vec![(0, PathState::Unknown, PathState::Ok), (15, PathState::Ok, PathState::WanDown)],
        ),
    ];
    for (name, tcp, want) in rows {
        let mut c = PathClassifier::new(Classify { debounce_ticks: 3, ..Classify::default() }, t0);
        let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
        let mut got = vec![];
        for i in 0..30 {
            let tcp = (i % 5 == 0).then(|| all(&[tcp(i), tcp(i)]));
            let a = Answers { gw: Some(res(P)), isp: Some(res(P)), net: all(&[P, P, P]), tcp, dns: None };
            let at = t0 + chrono::Duration::seconds(i);
            if let (_, Some(tr)) = classify_sample(&mut c, &mut hop, &probed(linked_sample(), a).s, at) {
                got.push((i, tr.from, tr.to));
            }
        }
        assert_eq!(got, want, "{name}: state changes (tick, from, to)");
    }
}

/// Review 0500 f4: a tick whose probes all failed on the host keeps its link, Wi-Fi, traffic and
/// IPv6 fields; only the probe fields lose the local failures.
#[test]
fn an_all_local_sample_keeps_its_other_fields() {
    use R::P;
    let mut s = linked_sample();
    s.freq_mhz = Some(5180);
    (s.rx_delta, s.tx_delta, s.pkt_delta) = (Some(1500), Some(700), Some(12));
    s.v6.net6 = Some(MultiResult { ok: 2, of: 2, rtt_ms: Some(9.0), host_ms: None });
    s.v6.state6 = Some(PathState::Ok);
    let a = Answers { gw: Some(res(P)), isp: Some(res(P)), net: all(&[P, P, P]), tcp: Some(all(&[P])), dns: None };
    let got = probed(s.clone(), a).s;
    let want = Sample { gw: None, isp: None, net: MultiResult { ok: 0, of: 0, rtt_ms: None, host_ms: None }, tcp: None, dns: None, ..s };
    assert_eq!(got, want);
}

/// Task 0503 (review 0500 r2 f1): default config, the path goes `wan_down` (3 timeouts), then the
/// host runs out of file descriptors: every probe is `fd_limit` for 30 ticks. The live state moves
/// to `unknown` after the hold (10 ticks) and the down time stops: a host fault is no network
/// down time.
#[test]
fn a_long_host_fault_ends_the_live_outage() {
    use R::{F, O, T};
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut cfg = Classify::default();
    cfg.resolve(1000);
    let mut set = super::super::paths::PathSet::new(&cfg, ["wlo1"].into_iter(), t0);
    let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
    let (mut il, mut acc) = (IfaceLive::default(), BucketAcc::default());
    let period = Duration::from_secs(1);
    for i in 0..34 {
        let r = match i {
            0 => O,
            1..=3 => T,
            _ => F,
        };
        // The router answers in the outage (`wan_down`, not `lan_down`); the host fault hits it too.
        let gw = if matches!(r, T) { O } else { r };
        let a = Answers { gw: Some(res(gw)), isp: Some(res(gw)), net: all(&[r, r, r]), tcp: (i % 5 == 0).then(|| all(&[r])), dns: None };
        let at = t0 + chrono::Duration::seconds(i);
        let mut s = probed(linked_sample(), a).s;
        let fed = set.feed(&mut hop, &mut s, false, at).expect("a path of the run");
        let p = LivePath { inst: fed.inst, deb: fed.debounced, since: fed.since, at, period };
        update_live_path(&mut il, &mut acc, &mut s, p);
    }
    assert_eq!(il.state, Some(PathState::Unknown), "live state after 30 ticks of fd_limit");
    assert_eq!(il.down_s, 10.0, "down time: wan_down from tick 3 up to the hold (tick 13)");
}

/// Task 0505 (review 0503 r1 f3, 0505 r1 f3): the live run builds its paths (`Paths::new`) from the
/// intervals of the config. With TCP every 30 s at 1 s ticks the hold is 2 TCP periods (60 ticks):
/// 30 ticks of `fd_limit` keep the measured state, the 60th moves it to `unknown`. A hold of the
/// default 10 ticks, the two intervals swapped, or `Paths::new` back on `PathSet::new` fails here.
#[tokio::test]
async fn the_live_paths_take_the_unknown_hold_from_the_tcp_period() {
    use R::{F, O};
    let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let mut cfg = crate::config::Config::default();
    cfg.classify.resolve(1000);
    cfg.intervals = crate::config::Intervals { probe_ms: 1000, tcp_s: 30, ..crate::config::Intervals::default() };
    let dir = tempfile::tempdir().unwrap();
    let (ctx, _stop) = crate::fs_network_facts::ctx_on(dir.path(), &["wlo1"], cfg).await;
    let mut paths = super::super::paths::Paths::new(&ctx, t0.into());
    let set = paths.set_mut();
    let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
    let mut states = vec![];
    for i in 0..=60 {
        let r = if i == 0 { O } else { F };
        let a = Answers { gw: Some(res(r)), isp: Some(res(r)), net: all(&[r, r, r]), tcp: None, dns: None };
        let mut s = probed(linked_sample(), a).s;
        let fed = set.feed(&mut hop, &mut s, false, t0 + chrono::Duration::seconds(i)).expect("a path of the run");
        states.push(fed.debounced);
    }
    let got = (states[30], states[59], states[60]);
    assert_eq!(got, (PathState::Ok, PathState::Ok, PathState::Unknown), "debounced state after 30, 59 and 60 ticks of fd_limit");
}

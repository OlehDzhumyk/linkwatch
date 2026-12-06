//! Per-tick probing of every interface, classification and live/state updates.

use super::*;
use crate::clock::{boot_ns, mono_ns};
use lw_sense::counters::Traffic;
use lw_sense::resolvers;

mod hop;
mod limits;
mod links;
mod overrun;
mod timing;
pub(super) use hop::IspHop;
use hop::*;
use links::LinkTrack;
use overrun::*;
use timing::TickClock;

/// Comparable part of a link state (bytes counters excluded).
pub(super) fn link_key(l: &LinkState) -> (bool, bool, bool, Option<Ipv4Addr>, Option<u8>, Option<Ipv4Addr>) {
    (l.present, l.up, l.carrier, l.ipv4, l.prefix_len, l.gateway)
}

/// Record carrier of an interface (`seen` maps it to the last time it had link). Returns true
/// when the interface may take part in the verdict (`classify::takes_part_in_verdict`).
pub(super) fn note_link(
    seen: &mut HashMap<String, chrono::DateTime<chrono::Utc>>,
    iface: &str,
    role: IfaceRole,
    carrier: bool,
    at: chrono::DateTime<chrono::Utc>,
) -> bool {
    if carrier {
        seen.insert(iface.to_string(), at);
    }
    classify::takes_part_in_verdict(role, carrier, seen.get(iface).copied(), at)
}

pub(super) async fn tick_loop(ctx: Ctx, summary: Arc<Mutex<Summary>>) -> anyhow::Result<()> {
    let cfg = ctx.cfg.clone();
    let period = Duration::from_millis(cfg.intervals.probe_ms);
    let timeout = Duration::from_millis(cfg.intervals.probe_timeout_ms);
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut rx = ctx.shutdown.clone();

    let now = chrono::Utc::now();
    // Per interface: the path classifier (it keeps the DNS memory and the scan tail of the path).
    // Made once here, so a tick allocates no key.
    let mut classifiers: HashMap<String, PathClassifier> =
        ctx.ifaces.iter().map(|(n, _)| (n.clone(), PathClassifier::new(cfg.classify.clone(), now))).collect();
    let mut accs: HashMap<String, BucketAcc> = HashMap::new();
    let mut links = LinkTrack::default();
    // Interfaces that had carrier at least once in this run. A path that never had link
    // (unused Ethernet port) takes no part in the verdict.
    let mut had_link: HashMap<String, chrono::DateTime<chrono::Utc>> = HashMap::new();
    // The live verdict, its start, and whether exactly one path takes part in it.
    let (mut verdict, mut verdict_since, mut one_path) = (Verdict::Unknown, now, false);
    let mut hold = OverrunHold::new(cfg.classify.debounce_ticks);
    let mut alert = OutageAlert::default();
    let mut tick: u64 = 0;
    let mut clock = TickClock::new(period, timeout);
    let dns_every = (cfg.intervals.dns_s * 1000 / cfg.intervals.probe_ms).max(1);
    let tcp_every = (cfg.intervals.tcp_s * 1000 / cfg.intervals.probe_ms).max(1);

    loop {
        tokio::select! {
            _ = ticker.tick() => {},
            r = rx.changed() => { if r.is_err() || *rx.borrow() { return Ok(()); } continue; }
        }
        let tick_start_mono = mono_ns();
        let at = chrono::Utc::now();

        let started_late = clock.start(&ctx, tick, at, tick_start_mono);

        let dns = dns_server_of_tick(tick, dns_every, || dns_servers(&ctx));
        let do_tcp = tick.is_multiple_of(tcp_every);
        // This tick's copy of the hop: the probes use its address, the answers go back below.
        let mut hop = ctx.isp();
        let st_active = ctx.speedtest_active.load(Ordering::Relaxed);
        let scanning = ctx.scanning_ifaces.lock().unwrap_or_else(|e| e.into_inner()).clone();

        let plan = TickPlan { isp: hop.addr(), dns, do_tcp, timeout };
        // Probe all interfaces concurrently.
        let mut futs = Vec::new();
        for (name, role) in ctx.ifaces.iter() {
            let (link, traffic) = links.read(&ctx, name);
            futs.push(probe_iface(ctx.cfg.clone(), plan, IfaceTick { iface: name.clone(), role: *role, link, traffic }));
        }
        let samples = futures::future::join_all(futs).await;
        let end_mono = mono_ns();
        let slowest = samples.iter().filter_map(|p| p.slowest_rtt_ms).reduce(f64::max);
        let overrun = clock.overrun(started_late, tick_start_mono, end_mono, slowest);

        let mut states = Vec::new();
        let mut sum = summary.lock().unwrap_or_else(|e| e.into_inner());
        sum.ticks += 1;
        for Probed { mut s, dns_ans, .. } in samples {
            s.speedtest_active = st_active;
            s.scan_active = scanning.contains(&s.iface);
            s.overrun = overrun;
            s.t = Some(at);
            check_dns_answers(&ctx, &s.iface, dns_ans);
            let Some(c) = classifiers.get_mut(&s.iface) else { continue };
            let (inst, tr) = classify_sample(c, &mut hop, &s, at);
            s.state = inst;
            if let Some(t) = &tr {
                ctx.emit(EventKind::StateChange { iface: s.iface.clone(), from: t.from, to: t.to, prev_duration_s: t.prev_duration_s });
            }
            let deb = c.state();
            sum.path_tick(&s, deb, tr.is_some(), period);
            if note_link(&mut had_link, &s.iface, s.role, s.link.carrier, at) {
                states.push(classify::VerdictPath { role: s.role, state: deb, gateway: c.gateway_evidence() });
            }
            let acc = accs.entry(s.iface.clone()).or_default();
            let path = LivePath { inst, deb, since: c.since(), at, period };
            ctx.live.update(|snap| {
                if let Some(il) = snap.ifaces.get_mut(&s.iface) {
                    update_live_path(il, acc, &mut s, path);
                }
            });
            ctx.store.send(Record::Sample(s));
        }

        ctx.isp_hop.write().unwrap_or_else(|e| e.into_inner()).merge(hop);
        // The verdict and its one-path fact are held together over late ticks: the alert here, the
        // headline, the advisor and the web read the same pair (ADR 0010 rule 3, task 0317).
        let (v, of_one_path) = hold.verdict((verdict, one_path), verdict_of_tick(&states, hop.known()), overrun, at);
        one_path = of_one_path;
        sum.verdict_tick(v, period);
        drop(sum);
        if v != verdict {
            emit_verdict_change(&ctx, verdict, v, at - verdict_since);
            (verdict, verdict_since) = (v, at);
        }
        if let Some(tx) = &ctx.notifier {
            let caveat = Caveat { host_stalled: hold.host_stalled(), one_path };
            alert.on_verdict(tx, verdict, hold.outage_since(verdict_since), caveat, at, cfg.alerts.min_outage_s);
        }
        ctx.live.update(|snap| {
            snap.verdict = Some(verdict);
            snap.verdict_since = Some(verdict_since);
            snap.one_path = one_path;
            snap.isp_hop = hop.addr();
        });
        ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
        tick += 1;
    }
}

/// The verdict of the paths of one tick, and whether exactly one path takes part in it.
fn verdict_of_tick(states: &[classify::VerdictPath], isp_known: bool) -> (Verdict, bool) {
    (classify::verdict_of(states, isp_known), classify::one_path(states))
}

/// The event of a verdict change from `from` to `to`; `from` lasted `held`.
fn emit_verdict_change(ctx: &Ctx, from: Verdict, to: Verdict, held: chrono::TimeDelta) {
    ctx.emit(EventKind::VerdictChange { from, to, prev_duration_s: held.num_milliseconds() as f64 / 1000.0 });
}

/// The rotation list of DNS servers of all paths of `ctx`.
fn dns_servers(ctx: &Ctx) -> Vec<Ipv4Addr> {
    resolvers::for_paths(ctx.ifaces.iter().map(|(n, _)| n.as_str()), &ctx.cfg.targets.dns_servers)
}

/// The DNS server of the tick `tick`, `None` when it has no DNS query (one every `dns_every`
/// ticks). The tick plan gives it to every path, so all paths ask the same server in the same
/// second (task 0303). `servers` is the rotation list ([`resolvers::for_paths`]); it is read on
/// DNS ticks only.
fn dns_server_of_tick(tick: u64, dns_every: u64, servers: impl FnOnce() -> Vec<Ipv4Addr>) -> Option<Ipv4Addr> {
    let every = dns_every.max(1);
    if !tick.is_multiple_of(every) {
        return None;
    }
    resolvers::server_of_round(&servers(), tick / every)
}

/// The passive security check of the DNS answers of one path (`dns_ans`: server and answers).
fn check_dns_answers(ctx: &Ctx, iface: &str, dns_ans: Option<(Ipv4Addr, Vec<Ipv4Addr>)>) {
    if let Some((srv, ans)) = dns_ans {
        let evs = ctx.security.lock().unwrap_or_else(|e| e.into_inner()).check_dns(iface, srv, &ctx.cfg.targets.dns_name, &ans);
        ctx.emit_all(evs);
    }
}

/// The states of one path in this tick, for the live snapshot.
#[derive(Clone, Copy)]
struct LivePath {
    /// The state of this tick alone.
    inst: PathState,
    /// The debounced state.
    deb: PathState,
    since: chrono::DateTime<chrono::Utc>,
    at: chrono::DateTime<chrono::Utc>,
    period: Duration,
}

/// Adds the sample `s` of one path to its live snapshot `il` (minute buckets, counters, state).
/// Sets the frequency of `s` from the live Wi-Fi station.
fn update_live_path(il: &mut IfaceLive, acc: &mut BucketAcc, s: &mut Sample, p: LivePath) {
    s.freq_mhz = il.wifi.as_ref().filter(|w| w.connected).and_then(|w| w.freq_mhz);
    agg::add_sample(&mut il.minutes, acc, s, p.inst, p.at);
    if let Some(b) = il.minutes.back_mut() {
        b.signal_dbm = il.wifi.as_ref().and_then(|w| w.signal_dbm).or(b.signal_dbm);
        b.busy_pct = il.channel_load.as_ref().map(|c| c.busy_pct).or(b.busy_pct);
    }
    il.ticks += 1;
    if s.gw.as_ref().is_some_and(|g| !g.ok) {
        il.gw_fail += 1;
    }
    if s.net.of > 0 && s.net.ok == 0 {
        il.net_fail += 1;
    }
    if classify::is_bad(p.deb) {
        il.down_s += p.period.as_secs_f64();
    }
    il.state = Some(p.deb);
    il.state_since = Some(p.since);
    il.last = Some(s.clone());
}

/// What every interface probes in one tick (the same for all interfaces).
#[derive(Clone, Copy)]
pub(super) struct TickPlan {
    isp: Option<Ipv4Addr>,
    /// The DNS server of this tick, the same for every path; `None`: no DNS query.
    dns: Option<Ipv4Addr>,
    do_tcp: bool,
    timeout: Duration,
}

/// Per-interface input of one tick.
pub(super) struct IfaceTick {
    iface: String,
    role: IfaceRole,
    link: LinkState,
    traffic: Traffic,
}

/// One interface after the probes of a tick.
pub(super) struct Probed {
    s: Sample,
    /// The DNS server and its answers, for the security check.
    dns_ans: Option<(Ipv4Addr, Vec<Ipv4Addr>)>,
    /// The largest RTT of any probe of this interface in the tick ([`TickClock::overrun`]).
    slowest_rtt_ms: Option<f64>,
}

pub(super) async fn probe_iface(cfg: Arc<Config>, plan: TickPlan, it: IfaceTick) -> Probed {
    let TickPlan { isp, dns, do_tcp, timeout } = plan;
    let IfaceTick { iface, role, link, traffic } = it;
    let t = &cfg.targets;
    let usable = link.present && link.up && link.carrier && link.ipv4.is_some();
    let s = Sample {
        iface: iface.clone(),
        role,
        link: link.clone(),
        gw: None,
        isp: None,
        net: MultiResult { ok: 0, of: t.internet.len() as u8, rtt_ms: None },
        tcp: None,
        dns: None,
        rx_delta: traffic.rx_bytes,
        tx_delta: traffic.tx_bytes,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta: traffic.packets,
    };
    if !usable {
        return Probed { s, dns_ans: None, slowest_rtt_ms: None };
    }
    let gw_target = t.gateway.or(link.gateway);
    let gw_f = async {
        match gw_target {
            Some(g) => Some(probe::icmp::ping(&iface, g, timeout).await),
            None => None,
        }
    };
    let isp_f = async {
        match isp {
            Some(h) => Some(probe::icmp::ping(&iface, h, timeout).await),
            None => None,
        }
    };
    let net_f = futures::future::join_all(t.internet.iter().map(|ip| probe::icmp::ping(&iface, *ip, timeout)));
    let tcp_f = async {
        if do_tcp && !t.tcp.is_empty() {
            Some(futures::future::join_all(t.tcp.iter().map(|a| probe::tcp::connect(&iface, *a, timeout))).await)
        } else {
            None
        }
    };
    let dns_f = async {
        let srv = dns?;
        let (res, ans) = probe::dns::query_with_answers(&iface, srv, &t.dns_name, timeout).await;
        Some((srv, res, ans))
    };
    let (gw, isp, net, tcp, dns) = tokio::join!(gw_f, isp_f, net_f, tcp_f, dns_f);
    probed(s, Answers { gw, isp, net, tcp, dns })
}

/// The answers of the probes of one interface in a tick.
struct Answers {
    gw: Option<ProbeResult>,
    isp: Option<ProbeResult>,
    net: Vec<ProbeResult>,
    tcp: Option<Vec<ProbeResult>>,
    /// The DNS server, its result and its answers.
    dns: Option<(Ipv4Addr, ProbeResult, Vec<Ipv4Addr>)>,
}

/// The sample `s` with the probe answers `a`, and the largest RTT of all of them.
fn probed(mut s: Sample, a: Answers) -> Probed {
    let Answers { gw, isp, net, tcp, dns } = a;
    let slowest_rtt_ms = slowest_rtt(gw.iter().chain(&isp).chain(&net).chain(tcp.iter().flatten()).chain(dns.as_ref().map(|(_, r, _)| r)));
    s.gw = gw;
    s.isp = isp;
    s.net = multi(&net);
    s.tcp = tcp.as_deref().map(multi);
    let dns_ans = match dns {
        Some((srv, res, ans)) => {
            s.dns = Some(res.from_server(srv));
            (!ans.is_empty()).then_some((srv, ans))
        }
        None => None,
    };
    Probed { s, dns_ans, slowest_rtt_ms }
}

/// The largest RTT of the probe results `rs`.
fn slowest_rtt<'a>(rs: impl Iterator<Item = &'a ProbeResult>) -> Option<f64> {
    rs.filter_map(|r| r.rtt_ms).reduce(f64::max)
}

pub(super) fn multi(rs: &[ProbeResult]) -> MultiResult {
    MultiResult {
        ok: rs.iter().filter(|r| r.ok).count() as u8,
        of: rs.len() as u8,
        rtt_ms: classify::median(rs.iter().filter_map(|r| r.rtt_ms)),
    }
}

#[cfg(test)]
mod verdict_input_tests {
    use super::*;

    use chrono::{Duration as CD, TimeZone, Utc};

    type Seen = HashMap<String, chrono::DateTime<chrono::Utc>>;

    fn tick(had: &mut Seen, at: chrono::DateTime<Utc>, wifi: PathState, eth: PathState, wifi_c: bool, eth_c: bool) -> Verdict {
        let mut states = Vec::new();
        if note_link(had, "wlan0", IfaceRole::Wifi, wifi_c, at) {
            states.push((IfaceRole::Wifi, wifi));
        }
        if note_link(had, "eth0", IfaceRole::Ethernet, eth_c, at) {
            states.push((IfaceRole::Ethernet, eth));
        }
        classify::verdict(&states, true)
    }

    fn t0() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
    }

    #[test]
    fn unused_ethernet_port_does_not_make_router_problem() {
        let mut had = Seen::new();
        assert_eq!(tick(&mut had, t0(), PathState::Ok, PathState::LinkDown, true, false), Verdict::AllOk);
        let v = tick(&mut had, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown, false, false);
        assert_eq!(v, Verdict::SinglePath);
    }

    #[test]
    fn both_paths_had_link_and_lost_it_is_router_problem() {
        let mut had = Seen::new();
        assert_eq!(tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true), Verdict::AllOk);
        let v = tick(&mut had, t0() + CD::seconds(1), PathState::LinkDown, PathState::LinkDown, false, false);
        assert_eq!(v, Verdict::RouterProblem);
    }

    #[test]
    fn cable_unplugged_long_before_wifi_drop_is_not_router_problem() {
        let mut had = Seen::new();
        tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
        tick(&mut had, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown, true, false);
        let v = tick(&mut had, t0() + CD::seconds(601), PathState::LinkDown, PathState::LinkDown, false, false);
        assert_ne!(v, Verdict::RouterProblem);
        assert_eq!(v, Verdict::SinglePath);
    }

    #[test]
    fn cable_and_wifi_lost_three_seconds_apart_is_router_problem() {
        let mut had = Seen::new();
        tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
        tick(&mut had, t0() + CD::seconds(1), PathState::Ok, PathState::LinkDown, true, false);
        let v = tick(&mut had, t0() + CD::seconds(4), PathState::LinkDown, PathState::LinkDown, false, false);
        assert_eq!(v, Verdict::RouterProblem);
    }

    #[test]
    fn reconnected_cable_counts_again() {
        let mut had = Seen::new();
        tick(&mut had, t0(), PathState::Ok, PathState::Ok, true, true);
        tick(&mut had, t0() + CD::seconds(600), PathState::Ok, PathState::LinkDown, true, false);
        tick(&mut had, t0() + CD::seconds(700), PathState::Ok, PathState::Ok, true, true);
        let v = tick(&mut had, t0() + CD::seconds(702), PathState::LinkDown, PathState::LinkDown, false, false);
        assert_eq!(v, Verdict::RouterProblem);
    }
}

#[cfg(test)]
mod probed_tests {
    use super::*;

    /// Task 0303: a DNS query every 3 ticks, servers A and B. The plan of a tick holds one server
    /// for all paths; it rotates per DNS tick and is `None` between them.
    #[test]
    fn a_dns_tick_has_one_server_in_turn_and_other_ticks_have_none() {
        let (a, b) = (Ipv4Addr::new(192, 0, 2, 1), Ipv4Addr::new(192, 0, 2, 2));
        let got: Vec<_> = (0..7).map(|t| dns_server_of_tick(t, 3, || vec![a, b])).collect();
        assert_eq!(got, [Some(a), None, None, Some(b), None, None, Some(a)]);
        assert_eq!(dns_server_of_tick(0, 3, Vec::new), None, "no server: no DNS query");
    }

    fn empty_sample() -> Sample {
        Sample {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link: LinkState::default(),
            gw: None,
            isp: None,
            net: MultiResult { ok: 0, of: 0, rtt_ms: None },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Unknown,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    /// Review 0286 S2: the slowest RTT of a tick comes from every probe, the gateway included.
    #[test]
    fn the_slowest_rtt_takes_every_probe_with_the_gateway() {
        let ok = ProbeResult::ok;
        let dns_srv = Ipv4Addr::new(192, 0, 2, 53);
        let answers = |gw: f64, dns: f64| Answers {
            gw: Some(ok(gw)),
            isp: Some(ok(8.0)),
            net: vec![ok(15.0), ProbeResult::fail("timeout"), ok(20.0)],
            tcp: Some(vec![ok(30.0)]),
            dns: Some((dns_srv, ok(dns), vec![])),
        };
        let p = probed(empty_sample(), answers(1290.0, 12.0));
        assert_eq!(p.slowest_rtt_ms, Some(1290.0), "the gateway answer read after the freeze");
        assert_eq!(p.s.dns.as_ref().and_then(|d| d.server), Some(dns_srv), "the server asked is recorded (task 0303)");
        assert_eq!(p.s.gw.as_ref().and_then(|g| g.rtt_ms), Some(1290.0));
        assert_eq!(probed(empty_sample(), answers(3.0, 41.0)).slowest_rtt_ms, Some(41.0), "the DNS answer");
        let none = Answers { gw: Some(ProbeResult::fail("timeout")), isp: None, net: vec![], tcp: None, dns: None };
        assert_eq!(probed(empty_sample(), none).slowest_rtt_ms, None, "no answer: no RTT");
    }
}

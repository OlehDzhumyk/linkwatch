//! Per-tick probing of every interface, classification and live/state updates.

use super::*;
use crate::clock::{boot_ns, mono_ns};
use lw_sense::counters::Traffic;
use lw_sense::probe::v6::Net6;
use lw_sense::resolvers;

mod dns_slot;
mod echo4;
mod hop;
mod host_part;
mod ipv6;
mod limits;
mod links;
mod local_error;
mod on_time;
mod open_incident;
mod open_run;
mod outage_alert;
mod overrun;
mod paths;
mod proof_gate;
mod tick_class;
mod timing;
pub(crate) mod trace_trigger;
mod verdict_track;
use dns_slot::{DnsAsk, DnsRound, RouterTry};
use echo4::Echo4;
pub(super) use hop::IspHop;
use hop::*;
pub(crate) use limits::TRACE_QUEUE;
use links::LinkTrack;
use on_time::OnTimePath;
pub(crate) use outage_alert::lang_of;
use outage_alert::*;
use overrun::*;
#[cfg(test)]
pub(super) use paths::PathSet;
use paths::{Paths, TickFacts};
use proof_gate::ProofGate;
use tick_class::{ClassOf, TickClass};
use timing::TickClock;
use verdict_track::VerdictTrack;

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
    tick_loop_on(&probe::v6::Kernel, ctx, summary).await
}

/// [`tick_loop`] with the probe sockets `net`: a test gives a fake.
async fn tick_loop_on<N: Net6 + Echo4>(net: &N, ctx: Ctx, summary: Arc<Mutex<Summary>>) -> anyhow::Result<()> {
    let cfg = ctx.cfg.clone();
    let period = Duration::from_millis(cfg.intervals.probe_ms);
    let timeout = Duration::from_millis(cfg.intervals.probe_timeout_ms);
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut rx = ctx.shutdown.clone();

    let now = chrono::Utc::now();
    let mut paths = Paths::new(&ctx, now);
    let mut links = LinkTrack::default();
    let mut runs = open_run::Runs::default();
    let mut verdict = VerdictTrack::new(cfg.classify.debounce_ticks, cfg.alerts.min_outage_s, now).with_lang(lang_of(cfg.alerts.lang));
    // A new loop has no open alert (task 0420): a restarted loop never sends the recovery of the
    // alert of the loop before, so its banner closes here.
    ctx.live.update(|s| s.outage_alert = None);
    let mut tick: u64 = 0;
    let mut clock = TickClock::new(period, timeout);
    let mut router_dns = lw_sense::probe::dns_set::RouterDns::default();
    let mut incident = open_incident::OpenIncident::default();
    let (mut traces, mut trace_due) = (spawn_trace_task(&ctx), trace_trigger::TraceTriggers::default()); // task 0226: level `deep` only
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

        let dns = DnsRound::of_tick(&ctx, tick, dns_every);
        let do_tcp = tick.is_multiple_of(tcp_every);
        // This tick's copy of the hop: the probes use its address, the answers go back below.
        let mut hop = ctx.isp();
        let speedtest_iface = ctx.speedtest.iface();
        let scanning = ctx.scanning_ifaces.lock().unwrap_or_else(|e| e.into_inner()).clone();

        let plan = TickPlan { isp: hop.addr(), do_tcp, timeout, dns6_round: ipv6::dns6_round(&ctx, tick, dns_every) };
        let ifaces = ctx.ifaces.get(); // in auto mode a new interface is a path from this tick on (task 0434)
        paths.adopt(&ctx, &ifaces, at);
        let samples = probe_all(&ctx, net, &ifaces, &mut links, plan, DnsPlan { round: dns.as_ref(), routers: &router_dns }).await;
        dns_slot::note_tries(&mut router_dns, samples.iter().filter_map(|p| p.router_try));
        let end_mono = mono_ns();
        let slowest = samples.iter().filter_map(|p| p.slowest_rtt_ms).reduce(f64::max);
        let overrun = clock.overrun(started_late, tick_start_mono, end_mono, slowest);

        let mut sum = summary.lock().unwrap_or_else(|e| e.into_inner());
        sum.ticks += 1;
        let late = clock.late(overrun);
        let scans = ctx.scans.of_tick(Duration::from_nanos(tick_start_mono), Duration::from_nanos(end_mono));
        let facts = TickFacts { at, period, overrun, host_late: late.host_late(), speedtest_iface, scanning, scans };
        let tp = paths.record(&ctx, &mut hop, &mut sum, samples, &facts);

        ctx.isp_hop.write().unwrap_or_else(|e| e.into_inner()).merge(hop);
        verdict.read_canary(&ctx.live, at); // the canary health facts: memory only (task 0461)
        let step = verdict.step(tp.of_tick(hop.known()), tp.on_time(hop.known()), late, tp.class(), at);
        sum.verdict_tick(step.live.verdict, period);
        drop(sum);
        incident.note(&ctx, step.live, verdict.outage_since(), at);
        verdict.publish(&ctx, step, hop.addr());
        offer_traces(&ctx, &mut traces, &mut trace_due, at);
        open_run::publish(&ctx.live, &ctx.cfg.classify, paths.classifiers(), &mut runs, at);
        ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
        tick += 1;
    }
}

/// Gives the traces and PMTU probes due after the tick at `at` to the trace task, without a wait
/// (task 0226). A dead task is started again.
fn offer_traces(
    ctx: &Ctx,
    queue: &mut crate::trace_task::TraceQueue,
    due: &mut trace_trigger::TraceTriggers,
    at: chrono::DateTime<chrono::Utc>,
) {
    let facts = ctx.live.read(|s| trace_trigger::facts_of(s, at));
    let reqs = due.step(ctx.evidence.deep(), &facts, at);
    if !reqs.is_empty() && queue.closed() {
        *queue = spawn_trace_task(ctx);
    }
    for r in reqs {
        queue.offer(r);
    }
}

/// The DNS round of a tick and the router tries so far: each path picks its query from them.
struct DnsPlan<'a> {
    round: Option<&'a DnsRound>,
    routers: &'a lw_sense::probe::dns_set::RouterDns,
}

/// Probes all interfaces `ifaces` concurrently, IPv6 through `net`. A path added in this tick
/// (hot add) gets the IPv6 round too.
async fn probe_all<N: Net6 + Echo4>(
    ctx: &Ctx,
    net: &N,
    ifaces: &[(String, IfaceRole)],
    links: &mut LinkTrack,
    plan: TickPlan,
    dns: DnsPlan<'_>,
) -> Vec<Probed> {
    let mut futs = Vec::new();
    for (name, role) in ifaces {
        let (link, traffic) = links.read(ctx, name);
        let gw = ctx.cfg.targets.gateway.and_then(as_v4).or(link.gateway);
        let dns = dns.round.and_then(|r| r.ask(gw, dns.routers));
        let dns6 = ipv6::dns6_of_path(name, plan.dns6_round);
        futs.push(probe_iface(net, ctx.cfg.clone(), plan, IfaceTick { iface: name.clone(), role: *role, link, traffic, dns, dns6 }));
    }
    futures::future::join_all(futs).await
}

/// The verdict of the paths of one tick, and whether exactly one path takes part in it. No stall
/// mark: only the hold sets it ([`VerdictTrack::step`]).
fn verdict_of_tick(states: &[classify::VerdictPath], isp_known: bool) -> LiveVerdict {
    LiveVerdict::new(classify::verdict_of(states, isp_known), classify::one_path(states))
}

/// The event of a verdict change from `from` to `to`; `from` lasted `held`. It says when `to`
/// shows the stall view (task 0364 Q1).
fn emit_verdict_change(ctx: &Ctx, from: Verdict, to: LiveVerdict, held: chrono::TimeDelta) {
    let prev_duration_s = held.num_milliseconds() as f64 / 1000.0;
    ctx.emit(EventKind::VerdictChange { from, to: to.verdict, prev_duration_s, host_stalled: to.host_stall_caveat() });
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
    do_tcp: bool,
    timeout: Duration,
    /// The DNS round of the AAAA query of this tick (`ipv6::dns6_round`); `None`: no AAAA query.
    dns6_round: Option<u64>,
}

/// Per-interface input of one tick.
pub(super) struct IfaceTick {
    iface: String,
    role: IfaceRole,
    link: LinkState,
    traffic: Traffic,
    /// The DNS query of this path in this tick; `None`: no DNS query (task 0224).
    dns: Option<DnsAsk>,
    /// The resolver of the AAAA query of this path in this tick and its class (`ipv6::dns6_of_path`).
    dns6: Option<(std::net::Ipv6Addr, Dns6Class)>,
}

/// One interface after the probes of a tick.
pub(super) struct Probed {
    s: Sample,
    /// The DNS server and its answers, for the security check.
    dns_ans: Option<(Ipv4Addr, Vec<Ipv4Addr>)>,
    /// The largest RTT of any probe of this interface in the tick ([`TickClock::overrun`]).
    slowest_rtt_ms: Option<f64>,
    /// The DNS query asked the gateway ([`lw_sense::probe::dns_set::RouterDns::note`]).
    router_try: Option<RouterTry>,
}

/// The probes of one path: IPv4 and, beside them with a hard limit, IPv6 (task 0462). The IPv6
/// round does not depend on IPv4: an IPv6-only link gets it too.
pub(super) async fn probe_iface<N: Net6 + Echo4>(net: &N, cfg: Arc<Config>, plan: TickPlan, it: IfaceTick) -> Probed {
    let want = ipv6::want(&cfg.targets, &it.link, plan, it.dns6);
    let iface = it.iface.clone();
    let v4 = probe_v4(net, cfg.clone(), plan, it);
    let (mut p, round) = ipv6::beside_v4(v4, ipv6::round(net, &iface, &want), probe::v6::round_limit(plan.timeout)).await;
    p.s.v6 = ipv6::sample6(&want, round);
    p
}

/// The IPv4 probes of one path.
async fn probe_v4<N: Echo4>(net: &N, cfg: Arc<Config>, plan: TickPlan, it: IfaceTick) -> Probed {
    let TickPlan { isp, do_tcp, timeout, .. } = plan;
    let IfaceTick { iface, role, link, traffic, dns, .. } = it;
    let t = &cfg.targets;
    let usable = link.present && link.up && link.carrier && link.ipv4.is_some();
    let s = Sample {
        v6: Default::default(),
        iface: iface.clone(),
        role,
        link: link.clone(),
        gw: None,
        isp: None,
        // No probe sent yet: `of` counts what was sent ([`probed`]), so a path without link
        // stores "not measured" (0 of 0), not loss (task 0541).
        net: MultiResult { ok: 0, of: 0, rtt_ms: None, host_ms: None },
        tcp: None,
        dns: None,
        // The stored line cannot say "not read" yet: 0, as before, until task 0628.
        rx_delta: traffic.rx_bytes.unwrap_or(0),
        tx_delta: traffic.tx_bytes.unwrap_or(0),
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        scan_external: None,
        t: None,
        freq_mhz: None,
        dns_class: None,
        dns_answer: None,
        dns_used: None,
        pkt_delta: traffic.packets,
    };
    if !usable {
        return Probed { s, dns_ans: None, slowest_rtt_ms: None, router_try: None };
    }
    let gw_target = t.gateway.or(link.gateway.map(Into::into));
    let gw_f = async {
        match gw_target {
            Some(g) => Some(net.echo4(&iface, g, timeout).await),
            None => None,
        }
    };
    let isp_f = async {
        match isp {
            Some(h) => Some(net.echo4(&iface, h.into(), timeout).await),
            None => None,
        }
    };
    let net_f = futures::future::join_all(t.internet.iter().map(|ip| net.echo4(&iface, *ip, timeout)));
    let tcp_f = async {
        if do_tcp && !t.tcp.is_empty() {
            Some(futures::future::join_all(t.tcp.iter().map(|a| probe::tcp::connect(&iface, *a, timeout))).await)
        } else {
            None
        }
    };
    let dns_f = async {
        let ask = dns?;
        Some((ask, probe::dns::query_with_answers(&iface, ask.pick.server.into(), &t.dns_name, timeout).await))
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
    /// The DNS query and its reply.
    dns: Option<(DnsAsk, lw_sense::probe::dns::DnsReply)>,
}

/// The sample `s` with the probe answers `a`, and the largest RTT of all of them.
fn probed(mut s: Sample, a: Answers) -> Probed {
    let slowest_rtt_ms =
        slowest_rtt(a.gw.iter().chain(&a.isp).chain(&a.net).chain(a.tcp.iter().flatten()).chain(a.dns.as_ref().map(|(_, r)| &r.result)));
    let Answers { gw, isp, net, tcp, dns } = local_error::drop_local(a);
    s.gw = gw;
    s.isp = isp;
    s.net = multi(&net);
    s.tcp = tcp.as_deref().map(multi);
    let Some((ask, reply)) = dns else { return Probed { s, dns_ans: None, slowest_rtt_ms, router_try: None } };
    let router_try = dns_slot::record(&mut s, ask, &reply);
    // A records are IPv4, and the security check reads IPv4 only.
    let ans: Vec<Ipv4Addr> = reply.a.into_iter().filter_map(as_v4).collect();
    let dns_ans = (s.dns.is_some() && !ans.is_empty()).then_some((ask.pick.server, ans));
    Probed { s, dns_ans, slowest_rtt_ms, router_try }
}

/// The largest RTT of the probe results `rs`.
fn slowest_rtt<'a>(rs: impl Iterator<Item = &'a ProbeResult>) -> Option<f64> {
    rs.filter_map(|r| r.rtt_ms).reduce(f64::max)
}

pub(super) fn multi(rs: &[ProbeResult]) -> MultiResult {
    let (ok, of) = counts(rs.iter().filter(|r| r.ok).count(), rs.len());
    MultiResult { ok, of, rtt_ms: classify::median(rs.iter().filter_map(|r| r.rtt_ms)), host_ms: host_part::of_targets(rs) }
}

/// `ok` answers of `of` targets as the stored `u8` counts. More than 255 targets are stored as 255:
/// none, some and all stay what they are, because the classifier reads exactly these three (task 0598).
fn counts(ok: usize, of: usize) -> (u8, u8) {
    match (u8::try_from(ok), u8::try_from(of)) {
        (Ok(ok), Ok(of)) => (ok, of),
        _ if ok == of => (u8::MAX, u8::MAX),
        (ok, _) => (ok.unwrap_or(u8::MAX).min(u8::MAX - 1), u8::MAX),
    }
}

#[cfg(test)]
mod scan_external_tests;
#[cfg(test)]
mod silent_net;
#[cfg(test)]
mod speedtest_tests;
#[cfg(test)]
mod stall_oracle;
#[cfg(test)]
mod stall_tests;
#[cfg(test)]
mod state_line_tests; // task 0552: the journal line of a state change
#[cfg(test)]
mod tests;
#[cfg(test)]
mod verdict_input_tests;

#[cfg(test)]
mod probed_tests {
    use super::*;

    pub(super) fn empty_sample() -> Sample {
        Sample {
            v6: Default::default(),
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link: LinkState::default(),
            gw: None,
            isp: None,
            net: MultiResult { ok: 0, of: 0, rtt_ms: None, host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Unknown,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            scan_external: None,
            t: None,
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        }
    }

    /// Task 0598: 256 targets that answer are not "no target", and a loss among many is not hidden.
    #[test]
    fn many_targets_keep_none_some_and_all() {
        let rows = [
            (3, 2, (2, 3)),
            (255, 255, (255, 255)),
            (255, 254, (254, 255)),
            (256, 256, (255, 255)),
            (256, 255, (254, 255)),
            (256, 1, (1, 255)),
            (256, 0, (0, 255)),
            (257, 257, (255, 255)),
            (257, 256, (254, 255)),
            (0, 0, (0, 0)),
        ];
        for (of, ok, want) in rows {
            let rs: Vec<_> = (0..of).map(|i| if i < ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") }).collect();
            let m = multi(&rs);
            assert_eq!((m.ok, m.of), want, "{ok} of {of}");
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
            dns: Some((
                DnsAsk { pick: lw_sense::probe::dns_set::Pick { class: DnsClass::Public, server: dns_srv, used: false }, trial: false },
                lw_sense::probe::dns::DnsReply { result: ok(dns), answer: Some(DnsAnswer::Ok), a: vec![] },
            )),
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

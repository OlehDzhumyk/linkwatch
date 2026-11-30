//! Per-tick probing of every interface, classification and live/state updates.

use super::*;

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

/// Emits the suspend and clock-jump events of this tick and updates `last` (wall clock, monotonic
/// and boot clock at the last tick). Returns whether the tick started late (`overrun`).
fn note_clock(
    ctx: &Ctx,
    tick: u64,
    at: chrono::DateTime<chrono::Utc>,
    start_mono: u64,
    last: &mut (chrono::DateTime<chrono::Utc>, u64, u64),
    period: Duration,
) -> bool {
    let (wall_d, mono_d, boot_d) = (
        (at - last.0).num_milliseconds() as f64 / 1000.0,
        start_mono.saturating_sub(last.1) as f64 / 1e9,
        boot_ns().saturating_sub(last.2) as f64 / 1e9,
    );
    if tick > 0 {
        if boot_d - mono_d > 2.0 {
            ctx.emit(EventKind::SuspendGap { secs: boot_d - mono_d });
        } else if (wall_d - mono_d).abs() > 2.0 {
            ctx.emit(EventKind::ClockJump { wall_delta_s: wall_d, mono_delta_s: mono_d });
        }
    }
    *last = (at, start_mono, boot_ns());
    tick > 0 && mono_d > period.as_secs_f64() * 1.5
}

pub(super) async fn tick_loop(ctx: Ctx, summary: Arc<Mutex<Summary>>) -> anyhow::Result<()> {
    let cfg = ctx.cfg.clone();
    let period = Duration::from_millis(cfg.intervals.probe_ms);
    let timeout = Duration::from_millis(cfg.intervals.probe_timeout_ms);
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut rx = ctx.shutdown.clone();

    let now = chrono::Utc::now();
    let mut classifiers: HashMap<String, PathClassifier> =
        ctx.ifaces.iter().map(|(n, _)| (n.clone(), PathClassifier::new(cfg.classify.clone(), now))).collect();
    let mut accs: HashMap<String, BucketAcc> = HashMap::new();
    let mut prev_links: HashMap<String, LinkState> = HashMap::new();
    let mut prev_pkts: HashMap<String, u64> = HashMap::new();
    // DNS memory per interface: one lost UDP query is not an outage (`classify::DnsMemory`).
    let mut dns_mem: HashMap<String, classify::DnsMemory> = HashMap::new();
    // Interfaces that had carrier at least once in this run. A path that never had link
    // (unused Ethernet port) takes no part in the verdict.
    let mut had_link: HashMap<String, chrono::DateTime<chrono::Utc>> = HashMap::new();
    let mut verdict = Verdict::Unknown;
    let mut hold = OverrunHold::default();
    let mut verdict_since = now;
    let mut alert_sent_for: Option<Verdict> = None;
    let mut tick: u64 = 0;
    let mut clock = (chrono::Utc::now(), mono_ns(), boot_ns());
    let dns_every = (cfg.intervals.dns_s * 1000 / cfg.intervals.probe_ms).max(1);
    let tcp_every = (cfg.intervals.tcp_s * 1000 / cfg.intervals.probe_ms).max(1);

    loop {
        tokio::select! {
            _ = ticker.tick() => {},
            r = rx.changed() => { if r.is_err() || *rx.borrow() { return Ok(()); } continue; }
        }
        let tick_start_mono = mono_ns();
        let at = chrono::Utc::now();

        let overrun = note_clock(&ctx, tick, at, tick_start_mono, &mut clock, period);

        let do_dns = tick.is_multiple_of(dns_every);
        let do_tcp = tick.is_multiple_of(tcp_every);
        let isp = ctx.isp();
        let st_active = ctx.speedtest_active.load(Ordering::Relaxed);
        let scanning = ctx.scanning_ifaces.lock().unwrap_or_else(|e| e.into_inner()).clone();

        let plan = TickPlan { isp, do_dns, do_tcp, tick, dns_every, timeout };
        // Probe all interfaces concurrently.
        let mut futs = Vec::new();
        for (name, role) in ctx.ifaces.iter() {
            let l = link::read(name);
            if let Some(prev) = prev_links.get(name)
                && link_key(prev) != link_key(&l)
            {
                ctx.emit(EventKind::LinkChange { iface: name.clone(), from: prev.clone(), to: l.clone() });
            }
            let rx_delta = prev_links.get(name).map_or(0, |p| l.rx_bytes.saturating_sub(p.rx_bytes));
            let tx_delta = prev_links.get(name).map_or(0, |p| l.tx_bytes.saturating_sub(p.tx_bytes));
            prev_links.insert(name.clone(), l.clone());
            let pkts = link::packets(name);
            let pkt_delta = match (pkts, prev_pkts.get(name)) {
                (Some(now), Some(prev)) => Some(now.saturating_sub(*prev)),
                _ => None,
            };
            if let Some(p) = pkts {
                prev_pkts.insert(name.clone(), p);
            }
            futs.push(probe_iface(
                ctx.cfg.clone(),
                plan,
                IfaceTick { iface: name.clone(), role: *role, link: l, rx_delta, tx_delta, pkt_delta },
            ));
        }
        let samples = futures::future::join_all(futs).await;

        let mut states = Vec::new();
        let mut sum = summary.lock().unwrap_or_else(|e| e.into_inner());
        sum.ticks += 1;
        for (mut s, dns_ans) in samples {
            s.speedtest_active = st_active;
            s.scan_active = scanning.contains(&s.iface);
            s.overrun = overrun;
            s.t = Some(at);
            if let Some((srv, ans)) = dns_ans {
                let sec_evs = ctx.security.lock().unwrap_or_else(|e| e.into_inner()).check_dns(&s.iface, srv, &cfg.targets.dns_name, &ans);
                ctx.emit_all(sec_evs);
            }
            // A DNS query lost while we saturate the link (speed test) or scan off-channel is
            // our own doing: keep it in the sample, but do not let it count towards DnsDown.
            let own_activity = s.speedtest_active || s.scan_active;
            let dns = dns_mem.entry(s.iface.clone()).or_default();
            dns.record(s.dns.as_ref(), own_activity, s.link.carrier);
            let Some(c) = classifiers.get_mut(&s.iface) else { continue };
            let (inst, tr) = c.feed(&s, isp.is_some(), dns.for_state(), at);
            s.state = inst;
            if let Some(t) = &tr {
                ctx.emit(EventKind::StateChange { iface: s.iface.clone(), from: t.from, to: t.to, prev_duration_s: t.prev_duration_s });
                *sum.transitions.entry(s.iface.clone()).or_default() += 1;
            }
            let deb = c.state();
            *sum.state_s.entry(s.iface.clone()).or_default().entry(state_name(deb)).or_default() += period.as_secs_f64();
            if note_link(&mut had_link, &s.iface, s.role, s.link.carrier, at) {
                states.push((s.role, deb));
            }
            let acc = accs.entry(s.iface.clone()).or_default();
            ctx.live.update(|snap| {
                if let Some(il) = snap.ifaces.get_mut(&s.iface) {
                    s.freq_mhz = il.wifi.as_ref().filter(|w| w.connected).and_then(|w| w.freq_mhz);
                    agg::add_sample(&mut il.minutes, acc, &s, inst, at);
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
                    if classify::is_bad(deb) {
                        il.down_s += period.as_secs_f64();
                    }
                    il.state = Some(deb);
                    il.state_since = Some(c.since());
                    il.last = Some(s.clone());
                }
            });
            ctx.store.send(Record::Sample(s));
        }

        let v = hold.verdict(verdict, classify::verdict(&states, isp.is_some()), overrun);
        *sum.verdict_s.entry(v.as_str().to_string()).or_default() += period.as_secs_f64();
        drop(sum);
        if v != verdict {
            ctx.emit(EventKind::VerdictChange {
                from: verdict,
                to: v,
                prev_duration_s: (at - verdict_since).num_milliseconds() as f64 / 1000.0,
            });
            verdict = v;
            verdict_since = at;
        }
        if let Some(tx) = &ctx.notifier {
            let outage = Outage { verdict, since: verdict_since, host_stalled: hold.host_stalled() };
            alert_on_verdict(tx, outage, at, cfg.alerts.min_outage_s, &mut alert_sent_for);
        }
        ctx.live.update(|snap| {
            snap.verdict = Some(verdict);
            snap.verdict_since = Some(verdict_since);
            snap.isp_hop = isp;
        });
        ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
        tick += 1;
    }
}

/// The live verdict over late ticks.
///
/// A tick that started late (`overrun`: CPU or disk stall, a slow host) has probes that timed out
/// because the measuring host was slow, not because the network failed. The verdict of such a
/// tick is not used: it would show a network fault in the live status, in the verdict-change
/// events and in the alerts, and the report headline would follow it. The held verdict stays.
///
/// The hold ends after [`classify::limits::MAX_HELD_OVERRUN_TICKS`] late ticks in a row. On an
/// overloaded host every tick is late, and a real outage must not stay hidden. A verdict taken
/// from a late tick after the hold is marked (`host_stalled`): the alert must not blame the
/// network for what can be a host stall.
#[derive(Default)]
struct OverrunHold {
    late_in_row: u32,
    /// The current verdict started, or continued, on a late tick after the hold ended.
    stalled: bool,
}

impl OverrunHold {
    fn verdict(&mut self, held: Verdict, of_tick: Verdict, overrun: bool) -> Verdict {
        let (v, past_hold) = if !overrun {
            self.late_in_row = 0;
            (of_tick, false)
        } else if self.late_in_row < classify::limits::MAX_HELD_OVERRUN_TICKS {
            self.late_in_row += 1;
            (held, false)
        } else {
            (of_tick, true)
        };
        self.stalled = past_hold || (v == held && self.stalled);
        v
    }

    /// True when the current verdict was seen on a late tick after the hold ended.
    fn host_stalled(&self) -> bool {
        self.stalled
    }
}

/// The live verdict that an outage alert is about.
#[derive(Clone, Copy)]
struct Outage {
    verdict: Verdict,
    since: chrono::DateTime<chrono::Utc>,
    /// The measuring host ran late during this verdict (`OverrunHold::host_stalled`).
    host_stalled: bool,
}

/// The outage alert. When the host ran late, the alert names the host, not the network.
fn outage_msg(verdict: Verdict, min_outage_s: u64, host_stalled: bool) -> notify::AlertMsg {
    let v_str = verdict.as_str();
    if host_stalled {
        return notify::AlertMsg {
            key: format!("outage:{v_str}"),
            title: format!("linkwatch: measuring host stalled ({v_str}, not confirmed as a network fault)"),
            body: format!(
                "Verdict {v_str} persisted for >= {min_outage_s} s while the measuring host started its ticks late. \
                 The probes can have timed out on the host, not on the network."
            ),
            urgent: false,
        };
    }
    notify::AlertMsg {
        key: format!("outage:{v_str}"),
        title: format!("linkwatch outage: {v_str}"),
        body: format!("Verdict {v_str} persisted for >= {min_outage_s} s"),
        urgent: true,
    }
}

/// Sends the outage alert once a bad verdict lasted `min_outage_s`, and the recovery message when
/// the paths are healthy again. `alert_sent_for` is the verdict of the outage alert still open.
fn alert_on_verdict(
    tx: &notify::Notifier,
    outage: Outage,
    at: chrono::DateTime<chrono::Utc>,
    min_outage_s: u64,
    alert_sent_for: &mut Option<Verdict>,
) {
    let Outage { verdict, since: verdict_since, host_stalled } = outage;
    // Every verdict but these names a failure. SinglePath is only returned when the single
    // comparable path is failing.
    let is_bad = !matches!(verdict, Verdict::AllOk | Verdict::Unknown);
    if is_bad && alert_sent_for.is_none() && (at - verdict_since).num_seconds() >= min_outage_s as i64 {
        tx.send(outage_msg(verdict, min_outage_s, host_stalled));
        *alert_sent_for = Some(verdict);
    } else if verdict == Verdict::AllOk
        && let Some(prev) = alert_sent_for.take()
    {
        tx.send(notify::AlertMsg {
            key: "outage:recovery".into(),
            title: "linkwatch recovered: all_ok".into(),
            body: format!("Recovered from {}", prev.as_str()),
            urgent: false,
        });
    }
}

/// What every interface probes in one tick (the same for all interfaces).
#[derive(Clone, Copy)]
pub(super) struct TickPlan {
    isp: Option<Ipv4Addr>,
    do_dns: bool,
    do_tcp: bool,
    tick: u64,
    dns_every: u64,
    timeout: Duration,
}

/// Per-interface input of one tick.
pub(super) struct IfaceTick {
    iface: String,
    role: IfaceRole,
    link: LinkState,
    rx_delta: u64,
    tx_delta: u64,
    pkt_delta: Option<u64>,
}

pub(super) async fn probe_iface(cfg: Arc<Config>, plan: TickPlan, it: IfaceTick) -> (Sample, Option<(Ipv4Addr, Vec<Ipv4Addr>)>) {
    let TickPlan { isp, do_dns, do_tcp, tick, dns_every, timeout } = plan;
    let IfaceTick { iface, role, link, rx_delta, tx_delta, pkt_delta } = it;
    let t = &cfg.targets;
    let usable = link.present && link.up && link.carrier && link.ipv4.is_some();
    let mut s = Sample {
        iface: iface.clone(),
        role,
        link: link.clone(),
        gw: None,
        isp: None,
        net: MultiResult { ok: 0, of: t.internet.len() as u8, rtt_ms: None },
        tcp: None,
        dns: None,
        rx_delta,
        tx_delta,
        state: PathState::Unknown,
        speedtest_active: false,
        overrun: false,
        scan_active: false,
        t: None,
        freq_mhz: None,
        pkt_delta,
    };
    if !usable {
        return (s, None);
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
        if !do_dns {
            return None;
        }
        let servers = if t.dns_servers.is_empty() { link::resolv_conf_servers() } else { t.dns_servers.clone() };
        if servers.is_empty() {
            return None;
        }
        // Rotate across servers so one broken resolver is visible but not dominant.
        let srv = servers[(tick / dns_every.max(1)) as usize % servers.len()];
        let (res, ans) = probe::dns::query_with_answers(&iface, srv, &t.dns_name, timeout).await;
        Some((srv, res, ans))
    };
    let (gw, isp_r, net, tcp, dns) = tokio::join!(gw_f, isp_f, net_f, tcp_f, dns_f);
    s.gw = gw;
    s.isp = isp_r;
    s.net = multi(&net);
    s.tcp = tcp.as_deref().map(multi);
    let dns_ans = match dns {
        Some((srv, res, ans)) => {
            s.dns = Some(res);
            (!ans.is_empty()).then_some((srv, ans))
        }
        None => None,
    };
    (s, dns_ans)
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
    fn a_late_tick_does_not_change_the_live_verdict() {
        // The host stalled: every probe of this tick timed out and the paths look dead.
        let stalled = classify::verdict(&[(IfaceRole::Wifi, PathState::LanDown), (IfaceRole::Ethernet, PathState::LanDown)], true);
        assert_eq!(stalled, Verdict::RouterProblem);
        assert_eq!(OverrunHold::default().verdict(Verdict::AllOk, stalled, true), Verdict::AllOk, "late tick: the held verdict stays");
        assert_eq!(OverrunHold::default().verdict(Verdict::Unknown, stalled, true), Verdict::Unknown, "also before the first verdict");
        assert_eq!(
            OverrunHold::default().verdict(Verdict::AllOk, stalled, false),
            Verdict::RouterProblem,
            "on time: the verdict of the tick"
        );
    }

    #[test]
    fn an_outage_is_not_hidden_when_every_tick_is_late() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let mut hold = OverrunHold::default();
        for i in 0..limit {
            assert_eq!(hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true), Verdict::AllOk, "late tick {i}: held");
        }
        assert_eq!(
            hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true),
            Verdict::RouterProblem,
            "too many late ticks: the tick's verdict"
        );
        // A tick on time starts the count again.
        assert_eq!(hold.verdict(Verdict::AllOk, Verdict::AllOk, false), Verdict::AllOk);
        assert_eq!(hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true), Verdict::AllOk, "held again after a tick on time");
    }

    #[test]
    fn an_outage_seen_after_the_hold_alerts_as_a_host_stall() {
        let limit = classify::limits::MAX_HELD_OVERRUN_TICKS;
        let mut hold = OverrunHold::default();
        for _ in 0..limit {
            hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true);
            assert!(!hold.host_stalled(), "held ticks keep the old verdict: nothing to mark");
        }
        let v = hold.verdict(Verdict::AllOk, Verdict::RouterProblem, true);
        assert_eq!(v, Verdict::RouterProblem);
        assert!(hold.host_stalled(), "the verdict came from a late tick after the hold");
        // The same verdict on time ticks: it started on a stalled host, the mark stays.
        assert_eq!(hold.verdict(v, Verdict::RouterProblem, false), Verdict::RouterProblem);
        assert!(hold.host_stalled());
        let msg = outage_msg(v, 60, hold.host_stalled());
        assert!(msg.title.contains("host stalled") && msg.title.contains("not confirmed"), "{}", msg.title);
        assert!(!msg.urgent, "a host stall is not an urgent network outage");
        // A new verdict on time drops the mark; its alert blames the network as before.
        assert_eq!(hold.verdict(v, Verdict::LineProblem, false), Verdict::LineProblem);
        assert!(!hold.host_stalled());
        let msg = outage_msg(Verdict::LineProblem, 60, hold.host_stalled());
        assert_eq!(msg.title, "linkwatch outage: line_problem");
        assert!(msg.urgent);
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

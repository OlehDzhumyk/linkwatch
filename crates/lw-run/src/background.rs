//! Periodic background tasks: security checks, heartbeat, ISP hop discovery, speed tests.

mod home_facts;

use super::*;
use crate::clock::mono_ns;
use crate::lease_task::LeaseServers;
use crate::target_watch::read::{GatewayRead, station_of};
use home_facts::HomePass;
use std::path::Path;

/// A sleep of a blocking thread that ends early on a stop. True on a stop.
pub(super) fn sleep_blocking_until_stop(ctx: &Ctx, d: Duration) -> bool {
    sleep_blocking_while(ctx, d, || true)
}

/// [`sleep_blocking_until_stop`] that also ends early, with false, once `same` is false: the
/// period in force changed (`deep` starts or ends, review 0431 r1 f9), so the loop retimes now.
pub(super) fn sleep_blocking_while(ctx: &Ctx, d: Duration, same: impl Fn() -> bool) -> bool {
    let until = std::time::Instant::now() + d;
    while std::time::Instant::now() < until {
        if ctx.stopping() {
            return true;
        }
        if !same() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    ctx.stopping()
}

/// Gateway / DHCP-server / gateway-MAC checks and the network fingerprint, every few seconds.
/// Kept out of the per-second probe loop: it reads lease files and the ARP table.
pub(super) async fn security_loop(ctx: Ctx) -> anyhow::Result<()> {
    const EVERY: Duration = Duration::from_secs(5);
    let mut rx = ctx.shutdown.clone();
    let servers = LeaseServers::under(Path::new("/"));
    loop {
        security_pass(&ctx, &servers).await;
        if sleep_or_stop(&mut rx, EVERY).await {
            return Ok(());
        }
    }
}

/// One pass over the paths of now. No socket is held across the wait after it.
async fn security_pass(ctx: &Ctx, servers: &LeaseServers) {
    let ifaces = ctx.ifaces.get();
    let has_wifi = ifaces.iter().any(|(_, r)| *r == IfaceRole::Wifi);
    // Opened at each read: a failed open gives no SSID (Unknown), and the next read tries again.
    let mut nl = if has_wifi { wifi::Nl80211::open().ok() } else { None };
    let mut home = HomePass::start(&ctx.live);
    for (name, role) in ifaces.iter() {
        let l = link::read_with(name, false);
        #[cfg(test)]
        let l = fs_b11_security_loop::link_of(name, l);
        // One read of the target watch per path, a path down too (task 0442): the gateway and
        // the SSID at the same moment. An unread link names no gateway and no address, as a path down.
        let l = l.as_ref();
        let read = GatewayRead::of(name, l, &ctx.cfg);
        #[cfg(test)]
        let read = fs_b11_security_loop::gateway_of(name, read);
        let (gw_ip, mac, group, sub) = (read.ip, read.mac.clone(), read.group_mac.clone(), read.subnet.clone());
        let station = station_of(name, *role, nl.as_mut());
        #[cfg(test)]
        let station = fs_b11_security_loop::station_of(name, station);
        home.add((name, *role), l, &read, station.as_ref(), nl.as_mut());
        let on_lan = ctx.observe_target(read.target(name, *role, station.and_then(|s| s.ssid)));
        let Some(l) = l.filter(|l| l.carrier && l.ipv4.is_some()) else { continue };
        let dhcp = servers.of(name, l).await;
        #[cfg(test)]
        let dhcp = fs_b11_security_loop::dhcp_of(name, dhcp);
        let evs = {
            let mut sec = ctx.security.lock().unwrap_or_else(|e| e.into_inner());
            // A gateway or DHCP server change counts only on the LAN of the session (rule:
            // `TargetWatch::on_session_lan`). On another network the target watch splits the
            // session (task 0498): no security event.
            let mut evs = if on_lan { sec.check_gateway_dhcp(name, l.gateway, dhcp) } else { Vec::new() };
            if let (Some(g), Some(m)) = (gw_ip, mac.as_deref()) {
                evs.extend(sec.check_gateway_mac(name, g, m));
            }
            if let (Some(g), Some(m)) = (gw_ip, group.as_deref()) {
                evs.extend(sec.check_gateway_group_mac(name, g, m));
            }
            evs
        };
        ctx.emit_all(evs);
        ctx.update_fingerprint(|fp| {
            let mut ch = false;
            if fp.gateway_ip.is_none()
                && let Some(g) = gw_ip
            {
                fp.gateway_ip = Some(g);
                ch = true;
            }
            ch |= fill_mac(&mut fp.gateway_mac, mac.as_deref());
            if fp.subnet.is_none()
                && let Some(sb) = sub
            {
                fp.subnet = Some(sb);
                ch = true;
            }
            ch
        });
    }
    home.write(&ctx.live);
}

/// Thresholds of the watchdog feed, each with its reason.
pub(super) mod limits {
    use std::time::Duration;

    /// How often the systemd watchdog is fed, apart from `heartbeat_s` (task 0497 f1). The unit has
    /// `WatchdogSec=30` (deploy/linkwatch.service): a third of it, so one late feed does not restart
    /// a healthy monitor. `heartbeat_s` may be 60, so it cannot be the feed period.
    pub const WATCHDOG_FEED_EVERY: Duration = Duration::from_secs(5);
    /// The tick loop is hung after this long without a tick: the watchdog is no longer fed, and
    /// systemd restarts the monitor once `WatchdogSec` (30 s) more has passed.
    pub const TICK_STALL_NS: u64 = 15_000_000_000;
}

/// Writes a heartbeat record every `heartbeat_s` and feeds the systemd watchdog every
/// [`limits::WATCHDOG_FEED_EVERY`], only while the tick loop and the store writer are alive.
pub(super) async fn heartbeat_loop(ctx: Ctx) -> anyhow::Result<()> {
    use tokio::time::Instant;
    let mut rx = ctx.shutdown.clone();
    let every = Duration::from_secs(ctx.cfg.intervals.heartbeat_s.max(1));
    let (mut next_beat, mut next_feed) = (Instant::now(), Instant::now());
    loop {
        let now = Instant::now();
        if now >= next_beat {
            let up = mono_ns().saturating_sub(ctx.started_mono) as f64 / 1e9;
            ctx.store.send(Record::Heartbeat { uptime_s: up });
            next_beat = next_due(next_beat, every, now);
        }
        if now >= next_feed {
            feed_watchdog(&ctx);
            next_feed = next_due(next_feed, limits::WATCHDOG_FEED_EVERY, now);
        }
        if sleep_or_stop(&mut rx, next_beat.min(next_feed).saturating_duration_since(Instant::now())).await {
            return Ok(());
        }
    }
}

/// The next due time of a periodic job that was due at `due` and ran at `now`: one period after
/// `due`, so a late run causes no drift; after a stall of more than one period, one period after
/// `now`, so the missed beats are not made up (review 0497 r1 f3: one extra heartbeat at once).
fn next_due(due: tokio::time::Instant, every: Duration, now: tokio::time::Instant) -> tokio::time::Instant {
    let next = due + every;
    if next > now { next } else { now + every }
}

/// Feeds the systemd watchdog only while the probe loop and the store writer are alive.
fn feed_watchdog(ctx: &Ctx) {
    let since_tick = mono_ns().saturating_sub(ctx.last_tick_mono.load(Ordering::Relaxed));
    if !ctx.store.writer_alive() {
        error!("store writer stopped; not feeding watchdog so systemd restarts the monitor");
    } else if since_tick < limits::TICK_STALL_NS {
        #[cfg(test)]
        fs_e02_watchdog::fed();
        #[cfg(not(test))]
        crate::service_notice::watchdog();
    } else {
        warn!(secs = since_tick / 1_000_000_000, "probe loop stalled; not feeding watchdog");
    }
}

pub(super) async fn isp_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    // Wait after a failed discovery: 30 s, doubling up to 10 min. A silent ISP hop (common on
    // cable lines) then costs a few probes and log lines per hour, not one every 30 s.
    let mut miss_wait = ISP_RETRY_MIN_S;
    loop {
        // Prefer a wired interface for discovery: it is the more stable path.
        let ifaces = ctx.ifaces.get();
        let mut order: Vec<_> = ifaces.iter().collect();
        order.sort_by_key(|(_, r)| if *r == IfaceRole::Wifi { 1 } else { 0 });
        let mut found = None;
        for (name, _) in order {
            // The walk needs the gateway: an unread link has none to give.
            if let Some(gw) = link::read_with(name, false).filter(|l| l.carrier).and_then(|l| l.gateway) {
                found = probe::discover_isp_hop(name, gw.into(), Duration::from_secs(2)).await.and_then(as_v4);
                if found.is_some() {
                    break;
                }
            }
        }
        take_isp_hop(&ctx, found);
        // Retry soon while unknown (with backoff), rarely once found.
        let wait = if ctx.isp().addr().is_some() {
            miss_wait = ISP_RETRY_MIN_S;
            ctx.cfg.intervals.isp_rediscover_s.max(60)
        } else {
            let w = miss_wait;
            miss_wait = next_isp_retry(miss_wait);
            w
        };
        if sleep_or_stop(&mut rx, Duration::from_secs(wait)).await {
            return Ok(());
        }
    }
}

/// Takes the result `found` of one ISP hop discovery. A new address gives the note, the hop and the
/// fingerprint; the same address again, or no address (discovery failed), changes nothing.
pub(super) fn take_isp_hop(ctx: &Ctx, found: Option<Ipv4Addr>) {
    // `discover_isp_hop` returns only hops that answered echo; a silent or
    // private (second NAT) hop is logged there. The hop counts as known only after it
    // answers in the tick loop (`tick/hop.rs`), also when it is set in the config.
    let prev = ctx.isp().addr();
    if let Some(h) = found
        && prev != Some(h)
    {
        // The address of the ISP hop shows the home's place: DEBUG only (task 0542).
        info!("ISP first hop found");
        debug!(hop = %h, "ISP first hop");
        // The analyzer reads this note as the change of the hop (`analyze::hop`).
        ctx.emit(EventKind::Note { text: crate::analyze::hop::change_note(h, prev) });
        // A new address resets "known": it must answer in the tick loop first.
        ctx.isp_hop.write().unwrap_or_else(|e| e.into_inner()).set(h);
        ctx.update_fingerprint(|fp| {
            if fp.isp_hop != Some(h) {
                fp.isp_hop = Some(h);
                true
            } else {
                false
            }
        });
    }
}

/// Starts the trace task of a tick loop (task 0226) and gives its queue. The task ends when the
/// queue closes (the tick loop ended) after the trace in progress: a stop cancels that trace and
/// its event is still written (spec §7). The tick loop starts a new task when this one died.
pub(super) fn spawn_trace_task(ctx: &Ctx) -> crate::trace_task::TraceQueue {
    let (tx, rx) = mpsc::channel(crate::trace_task::TRACE_QUEUE);
    tokio::spawn(crate::trace_task::trace_loop(ctx.clone(), rx));
    crate::trace_task::TraceQueue::new(tx)
}

const ISP_RETRY_MIN_S: u64 = 30;
const ISP_RETRY_MAX_S: u64 = 600;

fn next_isp_retry(prev: u64) -> u64 {
    (prev * 2).clamp(ISP_RETRY_MIN_S, ISP_RETRY_MAX_S)
}

/// The journal line of one speed test.
pub(super) fn log_speed(r: &SpeedResult) {
    info!(iface = %iface_alias(&r.iface), mbps = ?r.mbps, err = ?r.err, "speed test");
}

pub(super) async fn speed_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let started = chrono::Utc::now();
    let mut last: Option<chrono::DateTime<chrono::Utc>> = None;
    loop {
        let next = agg::next_speed_test(&ctx.cfg.speed, last, started);
        let wait = (next - chrono::Utc::now()).to_std().unwrap_or(Duration::ZERO);
        if sleep_or_stop(&mut rx, wait).await {
            return Ok(());
        }
        // One interface at a time, never in parallel.
        for (name, _) in ctx.ifaces.get().iter() {
            if ctx.stopping() {
                return Ok(());
            }
            // No test on a link that nobody read: a test on a path without link would store a failure.
            if !link::read_with(name, false).is_some_and(|l| l.carrier && l.ipv4.is_some()) {
                continue;
            }
            let on_this = ctx.speedtest.enter(name);
            let sp = &ctx.cfg.speed;
            let opts = speed::Opts {
                max_bytes: sp.max_bytes,
                timeout: Duration::from_secs(sp.timeout_s),
                duration: Duration::from_secs(sp.duration_s),
                warmup: Duration::from_millis(sp.warmup_ms),
            };
            let r = tokio::select! {
                r = speed::download(name, &sp.urls, &opts) => Some(r),
                _ = rx.wait_for(|v| *v) => None,
            };
            drop(on_this);
            let Some(r) = r else { return Ok(()) };
            log_speed(&r);
            ctx.live.update(|s| {
                s.speed.push_back((chrono::Utc::now(), r.clone()));
                while s.speed.len() > 500 {
                    s.speed.pop_front();
                }
            });
            ctx.store.send(Record::Speed(r));
            // Let the link settle before the next interface.
            if sleep_or_stop(&mut rx, Duration::from_secs(5)).await {
                return Ok(());
            }
        }
        last = Some(chrono::Utc::now());
    }
}

#[cfg(test)]
mod isp_retry_tests {
    #[test]
    fn isp_retry_backs_off_to_ten_minutes() {
        let mut w = super::ISP_RETRY_MIN_S;
        let mut seen = vec![w];
        for _ in 0..8 {
            w = super::next_isp_retry(w);
            seen.push(w);
        }
        assert_eq!(seen, [30, 60, 120, 240, 480, 600, 600, 600, 600]);
    }
}

#[cfg(test)]
#[path = "tests/fs_b11_security_loop.rs"]
mod fs_b11_security_loop;

#[cfg(test)]
#[path = "tests/fs_e02_watchdog.rs"]
mod fs_e02_watchdog;

#[cfg(test)]
#[path = "tests/fs_c06_isp_hop.rs"]
mod fs_c06_isp_hop;

//! Observer host health and optional router (UPnP) telemetry.

use super::*;
use crate::model::{LinkState, PublicAddrClass, PublicAddrEvent, PublicAddrSource, ReaderName, ReaderWhy, RouterFactsEvent};
use crate::reader_state::{Read, router_why};
use lw_sense::probe::public_addr::{SALT_LEN, addr_hash, class_of};

/// Host health monitor (`host` stream) on a dedicated blocking thread.
pub(super) async fn host_loop(ctx: Ctx) -> anyhow::Result<()> {
    let c = ctx.clone();
    tokio::task::spawn_blocking(move || host_blocking(c)).await.context("host thread")?
}

pub(super) fn host_blocking(ctx: Ctx) -> anyhow::Result<()> {
    let mut mon = host::HostMonitor::with_accept(ctx.cfg.advisor.accept.clone());
    let mut told = host_push::Told::from_session(live_session_dir(&ctx).as_deref());
    loop {
        if ctx.stopping() {
            return Ok(());
        }
        let every = host_every(&ctx);
        let wifi_ps: BTreeMap<String, bool> = ctx.live.read(|s| {
            s.ifaces.iter().filter_map(|(n, il)| il.wifi.as_ref().and_then(|w| w.power_save).map(|ps| (n.clone(), ps))).collect()
        });
        let monitored: Vec<String> = ctx.ifaces.get().iter().map(|(name, _)| name.clone()).collect();
        let (sample, alerts) = mon.sample(store::free_bytes(&ctx.cfg.data_dir), wifi_ps, &monitored);
        ctx.live.update(|s| s.host = Some(sample.clone()));
        ctx.store.send(Record::Host(sample));
        if let Some(tx) = &ctx.notifier {
            for msg in host_push::pushes(&alerts, lang_of(ctx.cfg.alerts.lang), &mut told) {
                tx.send(msg);
            }
        }
        ctx.emit_all(alerts);
        if sleep_blocking_while(&ctx, every, || host_every(&ctx) == every) {
            return Ok(());
        }
    }
}

/// The directory of the live session, if one is open.
fn live_session_dir(ctx: &Ctx) -> Option<std::path::PathBuf> {
    ctx.live.read(|s| s.session.as_ref().map(|m| ctx.cfg.data_dir.join(&m.session)))
}

/// The host period in force, read at each round: the evidence level `deep` makes it faster (task 0431).
pub(super) fn host_every(ctx: &Ctx) -> Duration {
    Duration::from_secs(ctx.intervals().host_s.max(1))
}

pub(super) fn router_gateway(ctx: &Ctx) -> Option<Ipv4Addr> {
    if let Some(gw) = ctx.cfg.targets.gateway.and_then(as_v4) {
        return Some(gw);
    }
    let ifaces = ctx.ifaces.get();
    let mut order: Vec<_> = ifaces.iter().collect();
    order.sort_by_key(|(_, r)| if *r == IfaceRole::Wifi { 1 } else { 0 });
    for (name, _) in order {
        // An unread link names no gateway: the next path can.
        if let Some(l) = link::read_with(name, false)
            && l.carrier
            && let Some(gw) = l.gateway
        {
            return Some(gw);
        }
    }
    None
}

/// The path of `ifaces` whose default gateway is the host `router`; a wired one goes before Wi-Fi. A name is no
/// address, so it has no path.
fn path_of_router(ifaces: &[(String, IfaceRole)], router: &str, link_of: impl Fn(&str) -> Option<LinkState>) -> Option<String> {
    let gw = router.parse::<Ipv4Addr>().ok()?;
    let has_gw = |name: &str| link_of(name).is_some_and(|l| l.carrier && l.gateway == Some(gw));
    let of_router = ifaces.iter().filter(|(name, _)| has_gw(name));
    of_router.min_by_key(|(_, role)| *role == IfaceRole::Wifi).map(|(name, _)| name.clone())
}

/// When the outside address of the router becomes an event (task 0687): the first one of a router, and another one
/// that two answers in sequence have. A router with two lines can change the address in each answer, and that must
/// not write an event for each poll. No `Debug`: the salt must not reach a log line.
#[derive(Default)]
struct OutsideWatch {
    salt: Option<[u8; SALT_LEN]>,
    /// The host of the router that `told` and `pending` are of.
    router: String,
    told: Option<(String, PublicAddrClass)>,
    pending: Option<(String, PublicAddrClass)>,
}

impl OutsideWatch {
    /// The hash and the class to write now. The raw address ends here.
    fn note(&mut self, salt: &[u8; SALT_LEN], router: &str, addr: router::OutsideAddr) -> Option<(String, PublicAddrClass)> {
        if self.router != router {
            (self.router, self.told, self.pending) = (router.into(), None, None);
        }
        // No ISP hop: nobody on the internet saw this address, so a global one is `unknown`, never `public`.
        let seen = (addr_hash(salt, addr.raw()), class_of(addr.raw(), None));
        let before = self.pending.take();
        if self.told.as_ref() == Some(&seen) {
            return None;
        }
        if self.told.is_some() && before.as_ref() != Some(&seen) {
            self.pending = Some(seen);
            return None;
        }
        self.told = Some(seen.clone());
        Some(seen)
    }

    /// The salt of the live session. Without a session or its file there is no hash, so no event.
    fn salt(&mut self, ctx: &Ctx) -> Option<[u8; SALT_LEN]> {
        if self.salt.is_none() {
            let made = store::addr_salt::load_or_create(&live_session_dir(ctx)?);
            self.salt = made.inspect_err(|e| debug!("no salt for the outside address of the router: {e}")).ok();
        }
        self.salt
    }
}

/// Writes what the router said in the pause after a poll. `link_of` reads the link of a path.
fn record_pause(ctx: &Ctx, watch: &mut OutsideWatch, read: router::PauseRead, link_of: impl Fn(&str) -> Option<LinkState>) {
    let router::PauseRead { router, outside, facts } = read;
    // The router that answered, not the gateway of now: after a change of the gateway the old router can still answer.
    let iface = || path_of_router(&ctx.ifaces.get(), &router, &link_of);
    if let Some(addr) = outside
        && let Some(salt) = watch.salt(ctx)
        && let Some((hash, class)) = watch.note(&salt, &router, addr)
    {
        ctx.emit(EventKind::PublicAddr(PublicAddrEvent {
            iface: iface().unwrap_or_default(),
            source: PublicAddrSource::Upnp,
            hash,
            class,
        }));
    }
    if let Some(facts) = facts {
        ctx.emit(EventKind::RouterFacts(RouterFactsEvent { iface: iface(), ..facts }));
    }
}

pub(super) async fn router_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let mut poller = router::Poller::new();
    let mut prev_uptime: Option<u64> = None;
    let mut err_logged = false;
    let mut outside = OutsideWatch::default();
    let every = Duration::from_secs(ctx.cfg.router.interval_s.max(5));

    loop {
        let mut read = Read::Bad(ReaderWhy::NoAnswer); // no gateway: the router cannot be reached
        if let Some(gw) = router_gateway(&ctx) {
            match poller.poll(gw, &ctx.cfg.router).await {
                Ok(sample) => {
                    read = Read::Good;
                    err_logged = false;
                    if let (Some(prev), Some(cur)) = (prev_uptime, sample.uptime_s)
                        && cur + 30 < prev
                    {
                        ctx.emit(EventKind::Note { text: format!("router WAN uptime reset ({prev}s -> {cur}s)") });
                    }
                    if let Some(u) = sample.uptime_s {
                        prev_uptime = Some(u);
                    }
                    ctx.live.update(|s| s.router = Some(sample.clone()));
                    ctx.store.send(Record::Router(sample));
                }
                Err(e) => {
                    read = Read::Bad(router_why(&e));
                    if !err_logged {
                        // The error text names the gateway address: it goes to DEBUG only (task 0542).
                        warn!("router UPnP poll failed (the cause is in the DEBUG log)");
                        debug!(gateway = %gw, "router UPnP poll failed: {e:#}");
                        err_logged = true;
                    }
                }
            }
        }
        ctx.note_read(ReaderName::RouterUpnp, None, read);
        // The other requests go into the pause and end before it does, so the next poll keeps its time.
        let next = tokio::time::Instant::now() + every;
        if let Read::Good = read {
            let more = tokio::select! {
                more = poller.read_in_pause(every) => more,
                _ = rx.wait_for(|stop| *stop) => return Ok(()),
            };
            record_pause(&ctx, &mut outside, more, |name| link::read_with(name, false));
        }
        if sleep_or_stop(&mut rx, next.saturating_duration_since(tokio::time::Instant::now())).await {
            return Ok(());
        }
    }
}

/// A speed test or an active Wi-Fi scan runs: a LAN sweep now would disturb it.
fn lan_busy(ctx: &Ctx) -> bool {
    ctx.speedtest.any() || !ctx.scanning_ifaces.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
}

/// A subnet in CIDR form. Its own type, so it cannot take the place of an interface name.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Cidr(String);

/// One sweep target.
struct LanTarget {
    iface: String,
    ip: Ipv4Addr,
    prefix: u8,
    subnet: Cidr,
}

/// The own addresses of all paths, and one target per subnet (wired paths first).
fn lan_targets(ctx: &Ctx) -> (Vec<Ipv4Addr>, Vec<LanTarget>) {
    let ifaces = ctx.ifaces.get();
    let mut order: Vec<_> = ifaces.iter().collect();
    order.sort_by_key(|(_, r)| if *r == IfaceRole::Wifi { 1 } else { 0 });

    let mut own_ips = Vec::new();
    let mut links = Vec::with_capacity(order.len());
    for (name, _) in order {
        // An unread link names no subnet to count.
        let Some(l) = link::read_with(name, false) else { continue };
        if let Some(ip) = l.ipv4 {
            own_ips.push(ip);
        }
        links.push((name.clone(), l));
    }

    let mut seen_subnets = HashSet::new();
    let mut targets = Vec::new();
    for (iface, l) in links {
        if l.carrier
            && let (Some(ip), Some(prefix)) = (l.ipv4, l.prefix_len)
            && (lan::MIN_PREFIX..=30).contains(&prefix)
        {
            let subnet = Cidr(subnet_cidr(ip.into(), prefix));
            if seen_subnets.insert(subnet.clone()) {
                targets.push(LanTarget { iface, ip, prefix, subnet });
            }
        }
    }
    (own_ips, targets)
}

/// Logs one sweep result, shows it live and stores it.
pub(super) fn record_lan(ctx: &Ctx, iface: &str, prefix: u8, c: lan::LanCount) {
    let sample = LanSample {
        iface: iface.to_string(),
        prefix_len: Some(prefix),
        probed: c.probed,
        ping_alive: c.ping_alive,
        arp_alive: c.arp_alive,
        unique_seen: c.unique_seen,
    };
    info!(
        iface = %iface_alias(iface),
        arp_alive = sample.arp_alive,
        ping_alive = sample.ping_alive,
        unique_seen = sample.unique_seen,
        "LAN device sweep"
    );
    ctx.live.update(|s| {
        s.lan = Some(sample.clone());
        s.lan_history.push_back(crate::live::LanPoint {
            t: chrono::Utc::now(),
            arp_alive: sample.arp_alive,
            ping_alive: sample.ping_alive,
            unique_seen: sample.unique_seen,
        });
        while s.lan_history.len() > crate::live::LAN_HISTORY_KEPT {
            s.lan_history.pop_front();
        }
    });
    ctx.store.send(Record::Lan(sample));
}

pub(super) async fn lan_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let every = Duration::from_secs(ctx.cfg.intervals.lan_s.max(60));
    if sleep_or_stop(&mut rx, Duration::from_secs(20)).await {
        return Ok(());
    }
    let mut counters: HashMap<Cidr, lan::DeviceCounter> = HashMap::new();

    loop {
        if lan_busy(&ctx) {
            if sleep_or_stop(&mut rx, Duration::from_secs(15)).await {
                return Ok(());
            }
            continue;
        }
        let (own_ips, targets) = lan_targets(&ctx);

        let mut deferred = false;
        for LanTarget { iface, ip, prefix, subnet } in targets {
            if ctx.stopping() {
                return Ok(());
            }
            if lan_busy(&ctx) {
                deferred = true;
                break;
            }
            let counter = counters.entry(subnet).or_default();
            let res = tokio::select! {
                r = lan::count(&iface, ip, prefix, &own_ips, counter) => Some(r),
                _ = rx.wait_for(|v| *v) => None,
            };
            let Some(count) = res else {
                return Ok(());
            };
            if let Some(c) = count {
                record_lan(&ctx, &iface, prefix, c);
            }
        }

        let wait = if deferred { Duration::from_secs(15) } else { every };
        if sleep_or_stop(&mut rx, wait).await {
            return Ok(());
        }
    }
}

#[cfg(test)]
#[path = "tests/b3_observer_stop.rs"]
mod b3_observer_stop;

#[cfg(test)]
#[path = "tests/router_facts.rs"]
mod router_facts;

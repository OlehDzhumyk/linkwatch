//! The public address of each path (task 0225): a STUN Binding request every
//! [`limits::EVERY`] per path. A path that was down longer is asked at once when it turns good; a
//! path that flaps is not asked more often, and one server gets at most [`limits::PER_HOUR`]
//! requests of a path in an hour, the second requests for a changed address too (task 0598). It
//! writes a `PublicAddr` event on the first answer of the run and then only on a change
//! ([`Tracker`]).
//!
//! Off when `targets.stun` is empty (the default): the task does not start ([`wanted`]), so no
//! packet is sent. A path that is not good is not asked. An unanswered request gives no event and
//! no sample: STUN is never an outage (like a filtered port, FS C8). The task reads the path states
//! from the live view; it writes nothing to the tick.
//!
//! The class of an address needs the ISP hop of the same path. The hop of the run (`Ctx::isp_hop`)
//! can be of another path with another provider, so a plan looks for its own hop, once for each
//! address that it sees ([`PathPlan::hop_of`], task 0598).

use super::*;
use crate::model::{ReaderName, ReaderWhy};
use crate::reader_state::{Read, io_why, stun_why};
use lw_sense::probe::public_addr::{Next, SALT_LEN, Tracker, addr_hash};
use lw_sense::probe::stun;
use std::collections::VecDeque;
use std::net::{SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::time::Instant;

mod limits {
    use std::time::Duration;

    /// The least time between two rounds of one path: one small packet pair, and a reconnect with a
    /// new address shows within 5 min.
    pub(super) const EVERY: Duration = Duration::from_secs(300);
    /// The requests of one path to one server in [`HOUR`]: the rounds of [`EVERY`] and no more. The
    /// server is a third party. When a second request for a changed address has no place, the next
    /// round confirms the change, 5 min later.
    pub(super) const PER_HOUR: usize = 12;
    pub(super) const HOUR: Duration = Duration::from_secs(3600);
    /// How often the task reads the path states (a path that turns good waits at most this long).
    pub(super) const LOOK: Duration = Duration::from_secs(5);
    /// The time before a new search for the ISP hop of an address that had none: the longest wait of
    /// the discovery of the run (`ISP_RETRY_MAX_S`). A hop that never answers stays silent.
    pub(super) const HOP_AGAIN: Duration = Duration::from_secs(600);
    /// The wait for the answer at each TTL of the search, as in the discovery of the run.
    pub(super) const HOP_WAIT: Duration = Duration::from_secs(2);
    /// Addresses of one path whose hop is kept. A line gets a new address about once a day; a NAT
    /// pool gives a few. At the bound all are forgotten and searched again.
    pub(super) const HOPS: usize = 16;
}

/// The result of a round whose requests of the hour are used up: nothing was read, and the server is not the cause.
const NOT_SENT: Read = Read::Bad(ReaderWhy::Other);

/// The task runs only with at least one STUN server.
pub(crate) fn wanted(cfg: &config::Config) -> bool {
    !cfg.targets.stun.is_empty()
}

/// Starts the task of the session when [`wanted`].
pub(super) fn spawn(ctx: &Ctx, tasks: &mut tokio::task::JoinSet<()>) {
    if wanted(&ctx.cfg) {
        tasks.spawn(supervise("public_addr", ctx.clone(), public_addr_loop));
    }
}

pub(crate) async fn public_addr_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let dir = loop {
        if let Some(d) = ctx.live.read(|s| s.session.as_ref().map(|m| ctx.cfg.data_dir.join(&m.session))) {
            break d;
        }
        if sleep_or_stop(&mut rx, limits::LOOK).await {
            return Ok(());
        }
    };
    let salt = store::addr_salt::load_or_create(&dir).context("cannot read or make the addr_salt file").inspect_err(|e| {
        // Without the salt no path can be asked (task 0667). The other causes of a file are not those of a server.
        let why = io_why(e).filter(|w| *w == ReaderWhy::Permission).unwrap_or(ReaderWhy::Other);
        for (name, _) in ctx.ifaces.get().iter() {
            ctx.note_read(ReaderName::Stun, Some(name), Read::Bad(why));
        }
    })?;
    // Validation refuses an IPv6 server; `filter_map` only keeps the type.
    let servers: Vec<SocketAddrV4> =
        ctx.cfg.targets.stun.iter().filter_map(|s| if let SocketAddr::V4(v) = s { Some(*v) } else { None }).collect();
    let mut plans: HashMap<String, PathPlan> = HashMap::new();
    let start = Instant::now();
    loop {
        let good = ctx.live.read(good_paths);
        // The paths of the run: a hot-added path gets its plan at its first look.
        let ifaces = ctx.ifaces.get();
        for (name, _) in ifaces.iter() {
            let plan = plans.entry(name.clone()).or_insert_with(|| PathPlan::new(name, salt));
            let now = start.elapsed();
            if !plan.due(now, good.contains(name)) {
                if plan.not_asked(now) {
                    ctx.note_read(ReaderName::Stun, Some(name), plan.heard);
                }
                continue;
            }
            let net = Kernel { iface: name, start, targets: &ctx.cfg.targets, only_path: ifaces.len() == 1 };
            tokio::select! {
                ev = plan.round(&servers, &net) => {
                    if let Some(ev) = ev {
                        ctx.emit(EventKind::PublicAddr(ev));
                    }
                    ctx.note_read(ReaderName::Stun, Some(name), plan.heard);
                }
                _ = rx.wait_for(|stop| *stop) => return Ok(()),
            }
        }
        if sleep_or_stop(&mut rx, limits::LOOK).await {
            return Ok(());
        }
    }
}

/// The outside of one path: its clock, its STUN requests and the search for its ISP hop. A test
/// gives a script.
pub(crate) trait PathNet {
    /// The time since the start of the task.
    fn now(&self) -> Duration;
    /// One STUN request through the path.
    async fn ask(&self, server: SocketAddrV4) -> Result<SocketAddrV4, &'static str>;
    /// The ISP hop of the path. None: not found, or not known to be of this path.
    async fn find_hop(&self) -> Option<Ipv4Addr>;
}

struct Kernel<'a> {
    iface: &'a str,
    start: Instant,
    targets: &'a config::Targets,
    only_path: bool,
}

impl PathNet for Kernel<'_> {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
    async fn ask(&self, server: SocketAddrV4) -> Result<SocketAddrV4, &'static str> {
        stun::binding(self.iface, server, stun::STUN_TIMEOUT).await
    }
    async fn find_hop(&self) -> Option<Ipv4Addr> {
        if let Some(hop) = configured_hop(self.targets, self.only_path) {
            return Some(hop);
        }
        if !self.targets.isp_hop_auto {
            return None;
        }
        // The walk needs the gateway: without a read link there is none.
        let gateway = link::read_with(self.iface, false)?.gateway?;
        probe::discover_isp_hop(self.iface, gateway.into(), limits::HOP_WAIT).await.and_then(as_v4)
    }
}

/// The hop of the config, when it can only be of this path. With two or more paths the config does
/// not say whose hop it is.
fn configured_hop(targets: &config::Targets, only_path: bool) -> Option<Ipv4Addr> {
    targets.isp_hop.and_then(as_v4).filter(|_| only_path)
}

/// The paths whose last state lets a packet reach the internet: `ok` or `degraded`.
fn good_paths(s: &LiveSnapshot) -> HashSet<String> {
    s.ifaces.iter().filter(|(_, i)| matches!(i.state, Some(PathState::Ok | PathState::Degraded))).map(|(n, _)| n.clone()).collect()
}

/// When one path is asked, and what its answers gave.
pub(crate) struct PathPlan {
    tracker: Tracker,
    /// The salt of `tracker`, for the keys of `hops`.
    salt: [u8; SALT_LEN],
    /// The ISP hop found for each public address of the path; the key is the salted hash.
    hops: HashMap<String, FoundHop>,
    /// The time of the last round, since the start of the task.
    last: Option<Duration>,
    /// The times of the requests of the last [`limits::HOUR`] to each server.
    asked: HashMap<SocketAddrV4, VecDeque<Duration>>,
    /// The result of the last period of [`limits::EVERY`] for the event `reader_state` (task 0667): good only
    /// when one server answered.
    pub(crate) heard: Read,
    /// The start of the period of now: the last round, or the end of a period without one.
    period: Option<Duration>,
}

/// The result of one search for the ISP hop.
struct FoundHop {
    hop: Option<Ipv4Addr>,
    at: Duration,
}

impl PathPlan {
    pub(crate) fn new(iface: &str, salt: [u8; SALT_LEN]) -> Self {
        let tracker = Tracker::new(iface, salt);
        Self { tracker, salt, hops: HashMap::new(), last: None, asked: HashMap::new(), heard: NOT_SENT, period: None }
    }

    /// Whether to ask now (`now`: the time since the start of the task): never while the path is
    /// not good, and not sooner than [`limits::EVERY`] after the last round.
    pub(crate) fn due(&mut self, now: Duration, good: bool) -> bool {
        let due = good && self.last.is_none_or(|t| now.saturating_sub(t) >= limits::EVERY);
        if due {
            (self.last, self.period) = (Some(now), Some(now));
        }
        due
    }

    /// Whether a period ended in which no request was sent, because the path is not good: a failed read, one for
    /// each period. Without it the last state would stay true for a path that is down all night (task 0667).
    pub(crate) fn not_asked(&mut self, now: Duration) -> bool {
        let over = now.saturating_sub(*self.period.get_or_insert(now)) >= limits::EVERY;
        if over {
            (self.period, self.heard) = (Some(now), Read::Bad(ReaderWhy::NoAnswer));
        }
        over
    }

    /// Asks the servers in order until one answers; a change is asked of the same server once more
    /// ([`Next::Reprobe`]). No answer from any server: no event.
    pub(crate) async fn round(&mut self, servers: &[SocketAddrV4], net: &impl PathNet) -> Option<PublicAddrEvent> {
        self.heard = NOT_SENT;
        for &server in servers {
            let next = match self.ask(server, net).await {
                Ok(mapped) => self.answer(server, mapped, net).await,
                Err(code) => {
                    // The code only: the server is a configured public address, the answer is none.
                    tracing::debug!(%server, code, "no STUN answer");
                    continue;
                }
            };
            let next = match next {
                Next::Reprobe => {
                    let again = self.ask(server, net).await.ok()?;
                    self.answer(server, again, net).await
                }
                next => next,
            };
            return if let Next::Emit(ev) = next { Some(ev) } else { None };
        }
        None
    }

    /// One request to `server`, when it has a place in the hour.
    async fn ask(&mut self, server: SocketAddrV4, net: &impl PathNet) -> Result<SocketAddrV4, &'static str> {
        let now = net.now();
        let asked = self.asked.entry(server).or_default();
        while asked.front().is_some_and(|t| now.saturating_sub(*t) >= limits::HOUR) {
            asked.pop_front();
        }
        if asked.len() >= limits::PER_HOUR {
            return Err("asked_enough");
        }
        asked.push_back(now);
        let answer = net.ask(server).await;
        match answer {
            Ok(_) => self.heard = Read::Good,
            Err(code) if self.heard != Read::Good => self.heard = Read::Bad(stun_why(code)),
            Err(_) => {}
        }
        answer
    }

    /// Gives one answer to the tracker, with the ISP hop of this path.
    async fn answer(&mut self, server: SocketAddrV4, mapped: SocketAddrV4, net: &impl PathNet) -> Next {
        let hop = self.hop_of(*mapped.ip(), net).await;
        self.tracker.answer(server.into(), mapped, hop)
    }

    /// The ISP hop behind the address `mapped`. It is searched once for each address: a reconnect to
    /// another provider or a failover gives another address, and the hop of the old one says nothing
    /// about it. A search that found nothing is done again after [`limits::HOP_AGAIN`].
    async fn hop_of(&mut self, mapped: Ipv4Addr, net: &impl PathNet) -> Option<Ipv4Addr> {
        let key = addr_hash(&self.salt, mapped);
        let at = net.now();
        if let Some(f) = self.hops.get(&key).filter(|f| f.hop.is_some() || at.saturating_sub(f.at) < limits::HOP_AGAIN) {
            return f.hop;
        }
        let hop = net.find_hop().await;
        if self.hops.len() >= limits::HOPS {
            self.hops.clear();
        }
        self.hops.insert(key, FoundHop { hop, at });
        hop
    }
}

#[cfg(test)]
#[path = "public_addr_task_tests.rs"]
mod tests;

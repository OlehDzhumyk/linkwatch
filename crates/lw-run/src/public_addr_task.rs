//! The public address of each path (task 0225): a STUN Binding request every
//! [`limits::EVERY`] per path, and once when a path turns good again. It writes a `PublicAddr`
//! event on the first answer of the run and then only on a change ([`Tracker`]).
//!
//! Off when `targets.stun` is empty (the default): the task does not start ([`wanted`]), so no
//! packet is sent. A path that is not good is not asked. An unanswered request gives no event and
//! no sample: STUN is never an outage (like a filtered port, FS C8). The task reads the path states
//! from the live view; it writes nothing to the tick.

use super::*;
use lw_sense::probe::public_addr::{Next, SALT_LEN, Tracker};
use lw_sense::probe::stun;
use std::future::Future;
use std::net::{SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

mod limits {
    use std::time::Duration;

    /// The time between two requests of one path: one small packet pair, and a reconnect with a
    /// new address shows within 5 min.
    pub(super) const EVERY: Duration = Duration::from_secs(300);
    /// How often the task reads the path states (a path that turns good waits at most this long).
    pub(super) const LOOK: Duration = Duration::from_secs(5);
}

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

async fn public_addr_loop(ctx: Ctx) -> anyhow::Result<()> {
    let mut rx = ctx.shutdown.clone();
    let dir = loop {
        if let Some(d) = ctx.live.read(|s| s.session.as_ref().map(|m| ctx.cfg.data_dir.join(&m.session))) {
            break d;
        }
        if sleep_or_stop(&mut rx, limits::LOOK).await {
            return Ok(());
        }
    };
    let salt = store::addr_salt::load_or_create(&dir).context("cannot read or make the addr_salt file")?;
    // Validation refuses an IPv6 server; `filter_map` only keeps the type.
    let servers: Vec<SocketAddrV4> =
        ctx.cfg.targets.stun.iter().filter_map(|s| if let SocketAddr::V4(v) = s { Some(*v) } else { None }).collect();
    let mut paths: HashMap<String, PathPlan> = HashMap::new();
    let start = Instant::now();
    loop {
        let (good, hop) = ctx.live.read(|s| (good_paths(s), s.isp_hop));
        // The paths of the run: a hot-added path gets its plan at its first look.
        for (name, _) in ctx.ifaces.get().iter() {
            let plan = paths.entry(name.clone()).or_insert_with(|| PathPlan::new(name, salt));
            if !plan.due(start.elapsed(), good.contains(name)) {
                continue;
            }
            if let Some(ev) = plan.round(&servers, hop, |s| stun::binding(name, s, stun::STUN_TIMEOUT)).await {
                ctx.emit(EventKind::PublicAddr(ev));
            }
        }
        if sleep_or_stop(&mut rx, limits::LOOK).await {
            return Ok(());
        }
    }
}

/// The paths whose last state lets a packet reach the internet: `ok` or `degraded`.
fn good_paths(s: &LiveSnapshot) -> HashSet<String> {
    s.ifaces.iter().filter(|(_, i)| matches!(i.state, Some(PathState::Ok | PathState::Degraded))).map(|(n, _)| n.clone()).collect()
}

/// When one path is asked, and what its answers gave.
pub(crate) struct PathPlan {
    tracker: Tracker,
    /// The time of the last request, since the start of the task.
    last: Option<Duration>,
    was_good: bool,
}

impl PathPlan {
    pub(crate) fn new(iface: &str, salt: [u8; SALT_LEN]) -> Self {
        Self { tracker: Tracker::new(iface, salt), last: None, was_good: false }
    }

    /// Whether to ask now (`now`: the time since the start of the task): never while the path is
    /// not good; at once when it turns good (also the first time); else [`limits::EVERY`] after the
    /// last request.
    pub(crate) fn due(&mut self, now: Duration, good: bool) -> bool {
        let back = good && !self.was_good;
        self.was_good = good;
        let due = good && (back || self.last.is_none_or(|t| now.saturating_sub(t) >= limits::EVERY));
        if due {
            self.last = Some(now);
        }
        due
    }

    /// Asks the servers in order until one answers; a change is asked of the same server once more
    /// ([`Next::Reprobe`]). No answer from any server: no event.
    pub(crate) async fn round<F, Fut>(&mut self, servers: &[SocketAddrV4], hop: Option<Ipv4Addr>, mut ask: F) -> Option<PublicAddrEvent>
    where
        F: FnMut(SocketAddrV4) -> Fut,
        Fut: Future<Output = Result<SocketAddrV4, &'static str>>,
    {
        for &server in servers {
            let mapped = match ask(server).await {
                Ok(m) => m,
                Err(code) => {
                    // The code only: the server is a configured public address, the answer is none.
                    tracing::debug!(%server, code, "no STUN answer");
                    continue;
                }
            };
            let mut next = self.tracker.answer(server.into(), mapped, hop);
            if next == Next::Reprobe {
                next = match ask(server).await {
                    Ok(m) => self.tracker.answer(server.into(), m, hop),
                    Err(_) => Next::Nothing,
                };
            }
            return if let Next::Emit(ev) = next { Some(ev) } else { None };
        }
        None
    }
}

#[cfg(test)]
#[path = "public_addr_task_tests.rs"]
mod tests;

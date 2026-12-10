//! The `run` command: wires probes, classifier, Wi-Fi poller, speed tests and store together.
//! The root of the crate `lw-run` (ADR 0007): a service; the binary wires it to the web.
//! Every long-running part is a supervised task: an error or panic is recorded as an event and the
//! task restarts with backoff; the monitor as a whole keeps running.

mod background;
pub mod control;
mod counters_task;
mod frontend;
mod hot_add;
mod lease_task;
mod observer;
mod session_choice;
mod session_run;
mod speedtest_flag;
mod summary;
mod target_watch;
mod tick;
mod trace_task;
mod wifi_tasks;

pub use frontend::{Frontend, StartFrontend};
use lw_core::target_network::first_difference;
pub use lw_core::target_network::same_target;
use lw_core::{analyze, classify};
use lw_live::{self as live, agg};
use lw_sense::{clock, host, lan, link, probe, wifi};
pub use target_watch::read::read_targets;
use {lw_config as config, lw_model as model, lw_notify as notify, lw_router as router, lw_security as security};
use {lw_site as site, lw_speed as speed, lw_store as store};

use crate::agg::BucketAcc;
use crate::classify::PathClassifier;
use crate::config::Config;
use crate::control::SessionRequest;
use crate::live::{IfaceLive, Live, LiveSnapshot};
use crate::model::*;
use anyhow::Context;
use background::*;
use futures::FutureExt;
use lease_task::lease_loop;
use observer::*;
use session_choice::{choose_session, initial_fingerprint};
pub use session_run::NewCheck;
use session_run::run_session;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::Ipv4Addr;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use summary::Summary;
use tick::*;
use tokio::sync::{mpsc, watch};
use tracing::{error, info, warn};
use wifi_tasks::*;

#[derive(Debug, Clone, Default)]
pub struct RunOpts {
    pub point: Option<String>,
    pub label: Option<String>,
    pub new_session: bool,
    /// The readiness level of each finished start check of the process (task 0461). The binary
    /// runs the check beside the run (lw-run imports no lw-check); `None`: no check, unknown.
    pub readiness: Option<ReadinessFeed>,
    /// Starts one more start check for a session that a network change opened (task 0481 f2).
    pub new_check: Option<NewCheck>,
}

/// The readiness of the newest finished start check: `None` until the first one ends.
pub type ReadinessFeed = watch::Receiver<Option<StartReadiness>>;

/// Shared handles for all tasks.
#[derive(Clone)]
struct Ctx {
    cfg: Arc<Config>,
    store: Arc<store::StoreHandle>,
    live: Live,
    /// The paths of the run; in auto mode it grows when an interface appears (task 0434).
    ifaces: hot_add::IfaceList,
    /// Auto mode: where the rescan task finds new interfaces. None: the config lists them.
    hot_add: Option<hot_add::SysNet>,
    isp_hop: Arc<RwLock<tick::IspHop>>, // here, not in the tick loop: a restarted loop keeps it
    /// The interface that our speed test loads now (task 0354).
    speedtest: speedtest_flag::SpeedTestFlag,
    /// Interfaces currently running an active (off-channel) Wi-Fi scan.
    scanning_ifaces: Arc<Mutex<HashSet<String>>>,
    last_tick_mono: Arc<AtomicU64>,
    shutdown: watch::Receiver<bool>,
    started_mono: u64,
    security: Arc<Mutex<security::SecurityMonitor>>,
    /// The host fingerprint and the queue of the target watch (task 0442).
    fingerprint: target_watch::task::NetworkView,
    notifier: Option<notify::Notifier>,
    /// The sources of the evidence level in force (task 0431): the `deep` intervals.
    evidence: level_task::LevelNow,
}

impl Ctx {
    /// The intervals in force: the config with the `deep` rule of the evidence level (task 0431).
    fn intervals(&self) -> config::Intervals {
        self.evidence.intervals(&self.cfg.intervals)
    }
    fn emit(&self, ev: EventKind) {
        if let (Some(tx), EventKind::Security { detector, severity, iface, detail }) = (&self.notifier, &ev)
            && self.cfg.alerts.security_events
        {
            tx.send(notify::AlertMsg {
                key: format!("security:{detector}"),
                title: format!("linkwatch security alert: {detector} ({severity})"),
                body: format!("{}{detail}", iface.as_deref().map_or(String::new(), |i| format!("[{i}] "))),
                urgent: severity == "high",
            });
        }
        self.store.send(Record::Event(ev));
    }
    fn emit_all(&self, evs: Vec<EventKind>) {
        for ev in evs {
            self.emit(ev);
        }
    }
    /// Gives one observation of a path's network to the target watch; never waits.
    fn observe_target(&self, obs: target_watch::Observation) {
        self.fingerprint.observe(obs);
    }
    fn stopping(&self) -> bool {
        stop_wanted(&self.shutdown)
    }
    fn isp(&self) -> tick::IspHop {
        *self.isp_hop.read().unwrap_or_else(|e| e.into_inner())
    }
    fn update_fingerprint(&self, f: impl FnOnce(&mut NetworkFingerprint) -> bool) {
        let updated = {
            let mut fp = self.fingerprint.fp.lock().unwrap_or_else(|e| e.into_inner());
            if f(&mut fp) { Some(fp.clone()) } else { None }
        };
        if let Some(fingerprint) = updated {
            self.emit(EventKind::NetworkInfo { fingerprint });
        }
    }
}

/// The stop request, or a run dropped without one (closed channel, task 0437 item 2): loops end.
fn stop_wanted(shutdown: &watch::Receiver<bool>) -> bool {
    *shutdown.borrow() || shutdown.has_changed().is_err()
}

/// Sleep that ends early on shutdown. Returns true if shutdown was requested.
async fn sleep_or_stop(rx: &mut watch::Receiver<bool>, d: Duration) -> bool {
    if *rx.borrow() {
        return true;
    }
    tokio::select! {
        _ = tokio::time::sleep(d) => *rx.borrow(),
        r = rx.changed() => r.is_err() || *rx.borrow(),
    }
}

/// Run `make()` forever until shutdown, restarting after errors or panics with backoff.
async fn supervise<F, Fut>(name: &'static str, ctx: Ctx, make: F)
where
    F: Fn(Ctx) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let mut backoff = Duration::from_secs(1);
    loop {
        let started = std::time::Instant::now();
        let res = AssertUnwindSafe(make(ctx.clone())).catch_unwind().await;
        if ctx.stopping() {
            return;
        }
        let err = match res {
            Ok(Ok(())) => "task ended".to_string(),
            Ok(Err(e)) => format!("{e:#}"),
            Err(p) => {
                let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
                format!("panic: {}", msg.unwrap_or_else(|| "unknown".into()))
            }
        };
        error!(task = name, %err, "task stopped, restarting");
        ctx.emit(EventKind::TaskRestart { task: name.into(), error: err });
        if started.elapsed() > Duration::from_secs(60) {
            backoff = Duration::from_secs(1);
        }
        let mut rx = ctx.shutdown.clone();
        if sleep_or_stop(&mut rx, backoff).await {
            return;
        }
        backoff = (backoff * 2).min(Duration::from_secs(60));
    }
}

fn boot_id() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().to_string()).unwrap_or_else(|_| "unknown".into())
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into())
}

/// Resolve the interface list: configured ones, or auto-detected physical interfaces.
pub fn resolve_ifaces(cfg: &Config) -> Vec<(String, IfaceRole)> {
    resolve_ifaces_in(cfg, std::path::Path::new(link::SYS_NET))
}

/// [`resolve_ifaces`] with the sysfs directory `root` (a fake one in tests).
fn resolve_ifaces_in(cfg: &Config, root: &std::path::Path) -> Vec<(String, IfaceRole)> {
    if auto_mode(cfg) {
        link::list_candidates_in(root)
    } else {
        cfg.interfaces.iter().map(|i| (i.name.clone(), i.role.unwrap_or_else(|| link::detect_role(&i.name)))).collect()
    }
}

/// Auto mode: the config lists no interface, so the run takes the physical ones, also those that
/// appear later (task 0434).
pub fn auto_mode(cfg: &Config) -> bool {
    cfg.interfaces.is_empty()
}

/// What the next start of [`run`] does with the newest session (`linkwatch check`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStart {
    /// There is no session: the start opens the first one.
    First,
    /// The data folder is there, but this user cannot read it.
    Unreadable(std::io::ErrorKind),
    /// The start continues session `id`. `compared`: a path was found on the same network.
    Continues { id: String, compared: bool },
    /// A new session, because `iface` is on another network than session `previous`.
    OtherNetwork { previous: String, iface: String, step: TargetStep },
    /// A new session for another reason: age, point, label, note or measurement settings.
    NewSession { previous: String },
}

/// The answer of the start rule for a start now, with no command line option. `targets` is the
/// network of each path now ([`read_targets`]).
pub fn next_start(cfg: &Config, targets: &[PathTarget]) -> NextStart {
    match std::fs::read_dir(&cfg.data_dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return NextStart::Unreadable(e.kind()),
        _ => {}
    }
    let mut sessions = store::read::sessions(&cfg.data_dir);
    sessions.sort_by_key(|s| std::cmp::Reverse(s.1.started));
    let Some((_, newest)) = sessions.first() else { return NextStart::First };
    let (params, _) = start_params(cfg, &RunOpts::default(), load_site(cfg).as_deref());
    let choice = choose_session(&cfg.data_dir, &params, false, &config_json(cfg), targets);
    let previous = newest.session.clone();
    if choice.started.is_some() {
        let same = |a: &PathTarget| targets.iter().any(|b| a.iface == b.iface && matches!(same_target(a, b), TargetMatch::Same(_)));
        return NextStart::Continues { id: choice.id, compared: newest.targets.iter().any(same) };
    }
    match first_difference(&newest.targets, targets).filter(|_| choice.network_note.is_some()) {
        Some((iface, step)) => NextStart::OtherNetwork { previous, iface: iface.into(), step },
        None => NextStart::NewSession { previous },
    }
}

/// The optional site model. A broken site file must never stop the measurements: the error is
/// logged and the monitor runs without the map (points are then free text).
fn load_site(cfg: &Config) -> Option<Arc<site::Site>> {
    let path = cfg.site.file.as_ref()?;
    match site::Site::load(path) {
        Ok(s) => Some(Arc::new(s)),
        Err(e) => {
            // The error names the file: do not name it a second time.
            error!("the site map is not used: {e:#}");
            None
        }
    }
}

/// The point, label and note of a start: command line > control.json (the last choice made in the
/// web UI) > [site] in the config.
fn start_params(cfg: &Config, opts: &RunOpts, site: Option<&site::Site>) -> (SessionRequest, control::Source) {
    let cli = SessionRequest { point: opts.point.clone(), label: opts.label.clone(), note: None };
    let from_config = SessionRequest { point: cfg.site.point.clone(), label: cfg.site.label.clone(), note: None };
    control::initial(&cli, control::load(&cfg.data_dir), &from_config, site)
}

/// The configuration as `meta.json` stores it.
pub fn config_json(cfg: &Config) -> serde_json::Value {
    serde_json::to_value(cfg).unwrap_or(serde_json::Value::Null)
}

/// Parts that live as long as the process; sessions come and go inside.
struct Process {
    cfg: Arc<Config>,
    ifaces: hot_add::IfaceList,
    /// Auto mode: the rescan of the sessions (task 0434). None: the config lists the interfaces.
    hot_add: Option<hot_add::SysNet>,
    live: Live,
    config_json: serde_json::Value,
    /// The observation queue of the current session's target watch (tests feed it).
    watch_tap: target_watch::WatchTap,
    readiness: Option<ReadinessFeed>, // [`RunOpts::readiness`]
    new_check: Option<NewCheck>,
    /// The newest readiness level is of a network before a network change: no session writes it
    /// at open until a check of the network of now ends with a level (task 0481 r1 f1).
    level_stale: Arc<AtomicBool>,
}

impl Process {
    fn new(cfg: Arc<Config>, ifaces: Vec<(String, IfaceRole)>, live: Live) -> Self {
        let config_json = config_json(&cfg);
        let ifaces = hot_add::IfaceList::new(ifaces);
        let (readiness, new_check, level_stale) = (None, None, Default::default());
        Self { cfg, ifaces, hot_add: None, live, config_json, watch_tap: Default::default(), readiness, new_check, level_stale }
    }
}

/// How a session starts: whether a new one is forced, and a note for it (after a network change it
/// names the session before).
#[derive(Debug, Default)]
struct SessionStart {
    new_session: bool,
    note: Option<String>,
}

/// What ended a session.
enum SessionEnd {
    /// Signal (or test stop): the process exits.
    Stop(&'static str),
    /// Control command: close this session and start another one.
    Switch(SessionRequest, control::Reply),
    /// A path joined another network (task 0442): close this session and open a new one with the
    /// same point, label and note.
    NetworkChanged { previous: String, change: NetworkChange },
}

impl SessionEnd {
    /// The stop reason in the `stop` event.
    fn reason(&self) -> &'static str {
        match self {
            Self::Stop(r) => r,
            Self::Switch(..) => "switch",
            Self::NetworkChanged { .. } => "network_changed",
        }
    }
}

/// Runs the monitor until SIGTERM/SIGINT/SIGHUP. The web UI may switch sessions meanwhile.
pub async fn run(cfg: Config, opts: RunOpts, frontend: Option<StartFrontend>) -> anyhow::Result<()> {
    let (stop_tx, stop_rx) = mpsc::channel(4);
    tokio::spawn(signal_task(stop_tx));
    run_with(cfg, opts, Live::new(), control::channel(), stop_rx, frontend).await
}

/// [`run`] with injectable stop reasons and control channel (tests).
pub(crate) async fn run_with(
    cfg: Config,
    opts: RunOpts,
    live: Live,
    (ctl, ctl_rx): (control::ControlHandle, mpsc::Receiver<control::Command>),
    stop_rx: mpsc::Receiver<&'static str>,
    frontend: Option<StartFrontend>,
) -> anyhow::Result<()> {
    run_on(cfg, opts, live, (ctl, ctl_rx), stop_rx, frontend, hot_add::SysNet::default()).await
}

/// [`run_with`] with the sysfs directory and rescan period `sys` (tests give a fake one). In auto
/// mode an empty list is no error: the run waits for an interface (task 0434; before, it stopped
/// and `Restart=always` made a restart loop).
pub(crate) async fn run_on(
    cfg: Config,
    opts: RunOpts,
    live: Live,
    (ctl, mut ctl_rx): (control::ControlHandle, mpsc::Receiver<control::Command>),
    mut stop_rx: mpsc::Receiver<&'static str>,
    frontend: Option<StartFrontend>,
    sys: hot_add::SysNet,
) -> anyhow::Result<()> {
    let cfg = Arc::new(cfg);
    let ifaces = resolve_ifaces_in(&cfg, &sys.root);
    info!(?ifaces, "monitoring interfaces"); // empty in auto mode: the session notes that it waits

    let site = load_site(&cfg);
    std::fs::create_dir_all(&cfg.data_dir).with_context(|| format!("cannot create {}", cfg.data_dir.display()))?;

    let (params, source) = start_params(&cfg, &opts, site.as_deref());
    if let (Some(s), Some(p)) = (&site, &params.point) {
        anyhow::ensure!(s.point(p).is_some(), "point {p:?} is not defined in the site file");
    }
    info!(?source, point = ?params.point, label = ?params.label, "measurement");

    let mut p = Process::new(cfg.clone(), ifaces, live.clone());
    p.hot_add = auto_mode(&cfg).then_some(sys);
    (p.readiness, p.new_check) = (opts.readiness.clone(), opts.new_check.clone());
    // The one serial low-priority queue of the process (ADR 0013 D5 rule 8), for the web report
    // and the store of every session; `MemTotal` is read once here (D5 rule 1).
    let queue = heavy_queue::shared().context("cannot start the heavy-work thread")?;
    heavy_queue::install(heavy_queue::Analysis { queue, retention: cfg.storage.retention.clone(), mem_total: host::mem_total_bytes() });

    // The surface (the web server) lives for the whole process: it keeps its clone of `live`
    // and its SSE clients across session switches. The binary starts it (`frontend`).
    let (web_stop_tx, web_stop_rx) = watch::channel(false);
    let web_task = frontend.map(|start| {
        start(Frontend { live: live.clone(), data_dir: cfg.data_dir.clone(), site: site.clone(), control: ctl.clone(), stop: web_stop_rx })
    });
    drop(ctl);

    let res = session_loop(&p, params, opts.new_session, &mut stop_rx, &mut ctl_rx).await;
    let _ = web_stop_tx.send(true);
    if let Some(t) = web_task {
        let _ = tokio::time::timeout(Duration::from_secs(7), t).await;
    }
    res
}

/// Runs sessions one after another until a stop reason: a switch or a network change opens the next.
async fn session_loop(
    p: &Process,
    mut params: SessionRequest,
    new_session: bool,
    stop_rx: &mut mpsc::Receiver<&'static str>,
    ctl_rx: &mut mpsc::Receiver<control::Command>,
) -> anyhow::Result<()> {
    let mut start = SessionStart { new_session, ..Default::default() };
    let mut reply: Option<control::Reply> = None;
    let mut previous: Option<SessionRequest> = None;
    loop {
        match run_session(p, &params, &start, &mut reply, stop_rx, ctl_rx).await {
            Ok(SessionEnd::Stop(_)) => return Ok(()),
            Ok(SessionEnd::Switch(req, r)) => {
                info!(point = ?req.point, label = ?req.label, "switching to a new session");
                previous = Some(std::mem::replace(&mut params, req));
                start = SessionStart { new_session: true, ..Default::default() };
                reply = Some(r);
            }
            Ok(SessionEnd::NetworkChanged { previous: old, change }) => {
                info!(iface = %change.iface, "a path joined another network: opening a new session");
                let note = session_choice::network_note(&old, &change.iface, change.step);
                p.level_stale.store(true, Ordering::SeqCst); // the check of the process ran on the network before
                start = SessionStart { new_session: true, note: Some(note) };
                previous = None;
            }
            Err(e) => match (reply.take(), previous.take()) {
                // The new session did not open: report it and go back to the previous parameters.
                (Some(r), Some(old)) => {
                    error!("cannot start the requested session: {e:#}");
                    let _ = r.send(Err(format!("cannot start the session: {e:#}")));
                    params = old;
                    start = SessionStart::default();
                }
                _ => return Err(e),
            },
        }
    }
}

/// Sends a stop reason for every SIGTERM/SIGINT/SIGHUP. The handlers are installed once, so
/// no signal is lost between sessions.
async fn signal_task(tx: mpsc::Sender<&'static str>) {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut term), Ok(mut int), Ok(mut hup)) =
        (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup()))
    else {
        // Cannot install handlers: fall back to ctrl-c only.
        let _ = tokio::signal::ctrl_c().await;
        let _ = tx.send("interrupt").await;
        return;
    };
    loop {
        let r = tokio::select! {
            _ = term.recv() => "sigterm",
            _ = int.recv() => "sigint",
            _ = hup.recv() => "sighup",
        };
        if tx.send(r).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "tests/fs_network_facts.rs"]
mod fs_network_facts;
pub mod heavy_queue;
// Task 0326 round 2c (ADR 0013 D6).
mod daily_task;
pub use daily_task::{DailyBuilder, DayJob, install_daily_builder};
pub use daily_task::{EvidenceHook, install_evidence_hook}; // task 0427 part a2
mod bundle_task;
mod journal_task;
mod rtnl_task;
mod sentinels_task;
#[cfg(test)]
mod tests;
// Task 0431.
pub mod level_task;
// Task 0429: the opt-in statistics digest.
mod digest_task;
pub use digest_task::{DigestBuilder, DigestPeriod, install_digest_builder};
pub mod escalate_input; // task 0432: the one input of the escalation rule (check, web, run)
mod escalate_task;
// Task 0428: the one intake of marks.
pub mod mark_intake;

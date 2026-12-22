//! The `run` command: wires probes, classifier, Wi-Fi poller, speed tests and store together.
//! The root of the crate `lw-run` (ADR 0007): a service; the binary wires it to the web.
//! Every long-running part is a supervised task: an error or panic is recorded as an event and the
//! task restarts with backoff; the monitor as a whole keeps running.

mod alert_test;
mod background;
mod busy_channel;
mod config_json;
pub mod control;
mod counters_task;
mod frontend;
mod host_push;
mod hot_add;
mod ifaces;
mod lease_task;
mod log;
mod next_start;
mod observer;
mod scan_watch;
mod service_notice;
mod session_choice;
mod session_run;
mod speedtest_flag;
mod summary;
mod target_watch;
mod tick;
mod trace_task;
mod wifi_tasks;

pub use alert_test::alert_test;
pub use config_json::config_json;
pub use frontend::{Frontend, StartFrontend};
use ifaces::find_ifaces_in;
pub use ifaces::{Candidates, NoPath, auto_mode, find_ifaces, no_path, resolve_ifaces};
pub use log::panic::install_hook as install_panic_hook;
use lw_core::target_network::first_difference;
pub use lw_core::target_network::same_target;
use lw_core::{analyze, classify};
use lw_live::{self as live, agg};
/// The clock of [`lw_model::HomeFacts::read_boot_ns`], for the web layer.
pub use lw_sense::clock::boot_ns;
/// The route back to a peer, for the web layer (task 0576): it can wait, so use a blocking thread.
pub use lw_sense::peer_route::read as peer_route;
use lw_sense::{clock, host, lan, link, probe, wifi};
pub use next_start::{NextStart, next_start};
use next_start::{load_site, start_params};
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
use tracing::{debug, error, info, warn};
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
    /// Every Wi-Fi scan on the host, also by another program (task 0220, H6).
    scans: scan_watch::ScanWatch,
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
        log::event_line(&ev);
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
    /// Gives one observation of a path's network to the target watch; never waits. Returns whether
    /// the read is on the LAN of the session target of its path.
    fn observe_target(&self, obs: target_watch::Observation) -> bool {
        self.fingerprint.observe(obs)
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

/// The time stamp of the session, for a journal line (never the point or the label).
fn session_name_opt(ctx: &Ctx) -> Option<String> {
    ctx.live.read(|s| s.session.as_ref().map(|m| store::session_id::stamp_of(&m.session)))
}

fn session_name(ctx: &Ctx) -> String {
    session_name_opt(ctx).unwrap_or_else(|| "none".into())
}

/// Run `make()` forever until shutdown, restarting after errors or panics with backoff.
async fn supervise<F, Fut>(name: &'static str, ctx: Ctx, make: F)
where
    F: Fn(Ctx) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let mut backoff = Duration::from_secs(1);
    loop {
        log::panic::set_session(session_name_opt(&ctx));
        let started = std::time::Instant::now();
        let res = AssertUnwindSafe(make(ctx.clone())).catch_unwind().await;
        if ctx.stopping() {
            return;
        }
        let err = match res {
            Ok(Ok(())) => "task ended".to_string(),
            Ok(Err(e)) => format!("{e:#}"),
            Err(p) => format!("panic: {}", log::panic::scrub(&log::panic::payload_text(&*p))),
        };
        error!(task = name, session = %session_name(&ctx), err = %crate::log::panic::scrub(&err), "task stopped, restarting");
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
    /// The longest wait for the evidence bundles at the end of the run (tests make it short).
    bundle_wait: Duration,
    /// Keeps the kernel time stamps of the echo probes on between two echoes (task 0641).
    _echo_stamps: Option<lw_sense::probe::KeepOn>,
}

impl Process {
    fn new(cfg: Arc<Config>, ifaces: impl Into<hot_add::IfaceList>, live: Live) -> Self {
        let config_json = config_json(&cfg);
        let ifaces = ifaces.into();
        let (readiness, new_check, level_stale) = (None, None, Default::default());
        let (hot_add, watch_tap, bundle_wait) = (None, Default::default(), session_run::STOP_BUNDLE_WAIT);
        let _echo_stamps = lw_sense::probe::KeepOn::open();
        Self { cfg, ifaces, hot_add, live, config_json, watch_tap, readiness, new_check, level_stale, bundle_wait, _echo_stamps }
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

/// The refusal on an OS with no observer: the run would record a session that it cannot judge.
/// Tasks 0407 and 0408 remove it per OS. The binary calls it first, so no start check, web server
/// or session file starts.
pub fn require_observer() -> anyhow::Result<()> {
    if !cfg!(target_os = "linux") {
        anyhow::bail!(
            "run is not available on {}: this build has no observer for the measuring host, so it would record a session that it cannot judge. Nothing was recorded",
            std::env::consts::OS
        );
    }
    Ok(())
}

/// Runs the monitor until SIGTERM/SIGINT/SIGHUP. The web UI may switch sessions meanwhile.
pub async fn run(cfg: Config, opts: RunOpts, frontend: Option<StartFrontend>) -> anyhow::Result<()> {
    require_observer()?;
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
    let ifaces = hot_add::IfaceList::from(find_ifaces_in(&cfg, &sys.root));
    let paths = ifaces.get();
    let shown: Vec<_> = paths.iter().map(|(name, role)| (iface_alias(name), role)).collect();
    info!(ifaces = ?shown, "monitoring interfaces"); // empty: the session notes why (`IfaceList::notes`)

    let site = load_site(&cfg);
    store::make_data_dir(&cfg.data_dir)?;

    let (params, source) = start_params(&cfg, &opts, site.as_deref());
    if let (Some(s), Some(p)) = (&site, &params.point) {
        // The error goes to the journal: it names the setting, not the place name (task 0560).
        let setting = if opts.point.is_some() { "--point" } else { "`point` of `[site]` in the config" };
        anyhow::ensure!(s.point(p).is_some(), "the point that {setting} gives is not defined in the site file");
    }
    // The point and the label are the owner's own place names: DEBUG only (task 0542).
    info!(?source, "measurement");
    debug!(point = ?params.point, label = ?params.label, "measurement");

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
                info!("switching to a new session");
                previous = Some(std::mem::replace(&mut params, req));
                start = SessionStart { new_session: true, ..Default::default() };
                reply = Some(r);
            }
            Ok(SessionEnd::NetworkChanged { previous: old, change }) => {
                info!(iface = %iface_alias(&change.iface), "a path joined another network: opening a new session");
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
#[cfg(unix)]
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

/// Another system: stop on ctrl-c only.
#[cfg(not(unix))]
async fn signal_task(tx: mpsc::Sender<&'static str>) {
    let _ = tokio::signal::ctrl_c().await;
    let _ = tx.send("interrupt").await;
}

#[cfg(test)]
#[path = "tests/desk_lock.rs"]
mod desk_lock; // task 0616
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
// Task 0426: network manager signals (D-Bus).
mod managers_task;
mod public_addr_task; // task 0225: the public address of each path (STUN)

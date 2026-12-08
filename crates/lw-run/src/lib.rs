//! The `run` command: wires probes, classifier, Wi-Fi poller, speed tests and store together.
//! The root of the crate `lw-run` (ADR 0007): a service; the binary wires it to the web.
//! Every long-running part is a supervised task: an error or panic is recorded as an event and the
//! task restarts with backoff; the monitor as a whole keeps running.

mod background;
pub mod control;
mod counters_task;
mod frontend;
mod lease_task;
mod observer;
mod session_choice;
mod session_run;
mod speedtest_flag;
mod summary;
mod tick;
mod wifi_tasks;

pub use frontend::{Frontend, StartFrontend};
use lw_core::{analyze, classify};
use lw_live::{self as live, agg};
use lw_sense::{clock, host, lan, link, probe, wifi};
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
use session_run::run_session;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::Ipv4Addr;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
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
}

/// Shared handles for all tasks.
#[derive(Clone)]
struct Ctx {
    cfg: Arc<Config>,
    store: Arc<store::StoreHandle>,
    live: Live,
    ifaces: Arc<Vec<(String, IfaceRole)>>,
    isp_hop: Arc<RwLock<tick::IspHop>>, // here, not in the tick loop: a restarted loop keeps it
    /// The interface that our speed test loads now (task 0354).
    speedtest: speedtest_flag::SpeedTestFlag,
    /// Interfaces currently running an active (off-channel) Wi-Fi scan.
    scanning_ifaces: Arc<Mutex<HashSet<String>>>,
    last_tick_mono: Arc<AtomicU64>,
    shutdown: watch::Receiver<bool>,
    started_mono: u64,
    security: Arc<Mutex<security::SecurityMonitor>>,
    fingerprint: Arc<Mutex<NetworkFingerprint>>,
    notifier: Option<notify::Notifier>,
}

impl Ctx {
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
    fn stopping(&self) -> bool {
        *self.shutdown.borrow()
    }
    fn isp(&self) -> tick::IspHop {
        *self.isp_hop.read().unwrap_or_else(|e| e.into_inner())
    }
    fn update_fingerprint(&self, f: impl FnOnce(&mut NetworkFingerprint) -> bool) {
        let updated = {
            let mut fp = self.fingerprint.lock().unwrap_or_else(|e| e.into_inner());
            if f(&mut fp) { Some(fp.clone()) } else { None }
        };
        if let Some(fingerprint) = updated {
            self.emit(EventKind::NetworkInfo { fingerprint });
        }
    }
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
    if cfg.interfaces.is_empty() {
        link::list_candidates()
    } else {
        cfg.interfaces.iter().map(|i| (i.name.clone(), i.role.unwrap_or_else(|| link::detect_role(&i.name)))).collect()
    }
}

/// Parts that live as long as the process; sessions come and go inside.
struct Process {
    cfg: Arc<Config>,
    ifaces: Arc<Vec<(String, IfaceRole)>>,
    live: Live,
    config_json: serde_json::Value,
}

/// What ended a session.
enum SessionEnd {
    /// Signal (or test stop): the process exits.
    Stop(&'static str),
    /// Control command: close this session and start another one.
    Switch(SessionRequest, control::Reply),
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
    (ctl, mut ctl_rx): (control::ControlHandle, mpsc::Receiver<control::Command>),
    mut stop_rx: mpsc::Receiver<&'static str>,
    frontend: Option<StartFrontend>,
) -> anyhow::Result<()> {
    let cfg = Arc::new(cfg);
    let ifaces = resolve_ifaces(&cfg);
    anyhow::ensure!(!ifaces.is_empty(), "no network interfaces to monitor (set [[interfaces]] in the config)");
    info!(?ifaces, "monitoring interfaces");

    // Optional site model. A broken site file must never stop the measurements: the monitor
    // logs the error and runs without the map (points are then free text).
    let site = match &cfg.site.file {
        Some(p) => match site::Site::load(p) {
            Ok(s) => Some(Arc::new(s)),
            Err(e) => {
                error!("site file {} not used: {e:#}", p.display());
                None
            }
        },
        None => None,
    };
    std::fs::create_dir_all(&cfg.data_dir).with_context(|| format!("cannot create {}", cfg.data_dir.display()))?;

    // Command line > control.json (last choice made in the web UI) > [site] in the config.
    let cli = SessionRequest { point: opts.point.clone(), label: opts.label.clone(), note: None };
    let from_config = SessionRequest { point: cfg.site.point.clone(), label: cfg.site.label.clone(), note: None };
    let (mut params, source) = control::initial(&cli, control::load(&cfg.data_dir), &from_config, site.as_deref());
    if let (Some(s), Some(p)) = (&site, &params.point) {
        anyhow::ensure!(s.point(p).is_some(), "point {p:?} is not defined in the site file");
    }
    info!(?source, point = ?params.point, label = ?params.label, "measurement");

    let p = Process {
        cfg: cfg.clone(),
        ifaces: Arc::new(ifaces),
        live: live.clone(),
        config_json: serde_json::to_value(&*cfg).unwrap_or(serde_json::Value::Null),
    };

    // The surface (the web server) lives for the whole process: it keeps its clone of `live`
    // and its SSE clients across session switches. The binary starts it (`frontend`).
    let (web_stop_tx, web_stop_rx) = watch::channel(false);
    let web_task = frontend.map(|start| {
        start(Frontend { live: live.clone(), data_dir: cfg.data_dir.clone(), site: site.clone(), control: ctl.clone(), stop: web_stop_rx })
    });
    drop(ctl);

    let mut new_session = opts.new_session;
    let mut reply: Option<control::Reply> = None;
    let mut previous: Option<SessionRequest> = None;
    let res = loop {
        match run_session(&p, &params, new_session, &mut reply, &mut stop_rx, &mut ctl_rx).await {
            Ok(SessionEnd::Stop(_)) => break Ok(()),
            Ok(SessionEnd::Switch(req, r)) => {
                info!(point = ?req.point, label = ?req.label, "switching to a new session");
                previous = Some(std::mem::replace(&mut params, req));
                new_session = true;
                reply = Some(r);
            }
            Err(e) => match (reply.take(), previous.take()) {
                // The new session did not open: report it and go back to the previous parameters.
                (Some(r), Some(old)) => {
                    error!("cannot start the requested session: {e:#}");
                    let _ = r.send(Err(format!("cannot start the session: {e:#}")));
                    params = old;
                    new_session = false;
                }
                _ => break Err(e),
            },
        }
    };
    let _ = web_stop_tx.send(true);
    if let Some(t) = web_task {
        let _ = tokio::time::timeout(Duration::from_secs(7), t).await;
    }
    res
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

fn sleep_blocking_until_stop(ctx: &Ctx, d: Duration) -> bool {
    let until = std::time::Instant::now() + d;
    while std::time::Instant::now() < until {
        if ctx.stopping() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    ctx.stopping()
}

mod rtnl_task;
mod sentinels_task;
#[cfg(test)]
mod tests;

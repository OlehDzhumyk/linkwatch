//! One session: open the store, run all tasks, stop on a signal or a control command, close.

use super::*;
use crate::store::StoreHandle;
use crate::target_watch::read::read_targets;
use crate::target_watch::task::{watch_loop, watch_parts};
use futures::future::BoxFuture;
use tokio::sync::oneshot;
use tokio::task::JoinSet;

mod adapters;

/// Starts one new start check and gives its level when it ends; `None`: it did not end (task 0481
/// f2). The binary gives it (lw-run imports no lw-check): a run of its own, after the run that
/// goes on now, so its level is of the network of now.
#[derive(Clone)]
pub struct NewCheck(Arc<dyn Fn() -> BoxFuture<'static, Option<StartReadiness>> + Send + Sync>);

impl NewCheck {
    pub fn new(start: impl Fn() -> BoxFuture<'static, Option<StartReadiness>> + Send + Sync + 'static) -> Self {
        Self(Arc::new(start))
    }

    /// Starts the check; the future ends with its level.
    pub fn start(&self) -> BoxFuture<'static, Option<StartReadiness>> {
        (self.0)()
    }
}

impl std::fmt::Debug for NewCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewCheck")
    }
}

/// Feeds the systemd watchdog while `f` runs (a session switch stops the heartbeat task).
async fn with_watchdog<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::pin!(f);
    let mut every = tokio::time::interval(crate::background::limits::WATCHDOG_FEED_EVERY);
    loop {
        tokio::select! {
            r = &mut f => return r,
            _ = every.tick() => {
                crate::service_notice::watchdog();
            }
        }
    }
}

/// The stop of the service waits for evidence bundles until this long after the request to stop, and
/// a run that ends because no session opens waits as long ([`open_or_end`]). The
/// normal stop takes much less than 1 s, so they get nearly all of it. `TimeoutStopSec=20`: 10 s stay
/// for the web server (7 s) and the end of the process (2 s). The bundles that are left have their
/// `pending` entries.
pub(crate) const STOP_BUNDLE_WAIT: Duration = Duration::from_secs(10);

/// The bundle jobs of this session, of one that a split closed a moment ago, and of the recovery of
/// closed sessions, at the end of the run.
async fn finish_bundles(data_dir: std::path::PathBuf, limit: Duration) {
    let left = tokio::task::spawn_blocking(move || store::evidence::finish_bundles(&data_dir, limit)).await.unwrap_or_default();
    if left > 0 {
        warn!(
            bundles = left,
            "the service stops before these evidence bundles are written; the next start writes them when it comes within 1 h after the end of their windows; after that they are lost"
        );
    }
}

/// One session: open the store, run all tasks, stop on a signal or a control command, close.
/// `reply` (set when this session comes from a switch) is answered once the store is open;
/// on an open error it is left for the caller.
pub(crate) async fn run_session(
    p: &Process,
    params: &SessionRequest,
    start: &SessionStart,
    reply: &mut Option<control::Reply>,
    stop_rx: &mut mpsc::Receiver<&'static str>,
    ctl_rx: &mut mpsc::Receiver<control::Command>,
) -> anyhow::Result<SessionEnd> {
    let cfg = &p.cfg;
    let Opened { session, store, init_fp, targets, readiness } = open_or_end(p, params, start, reply).await?;
    let watch = watch_parts(targets, init_fp.unwrap_or_default(), &p.watch_tap);

    let (stop_tx, stop_rx_tasks) = watch::channel(false);
    let (notifier, notify_rx) = if cfg.alerts.enabled {
        let (tx, rx) = notify::channel();
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };
    let ctx = Ctx {
        cfg: cfg.clone(),
        store: store.clone(),
        live: p.live.clone(),
        ifaces: p.ifaces.clone(),
        hot_add: p.hot_add.clone(),
        isp_hop: Arc::new(RwLock::new(tick::IspHop::new(cfg.targets.isp_hop.and_then(as_v4)))),
        speedtest: Default::default(),
        scanning_ifaces: Arc::new(Mutex::new(HashSet::new())),
        scans: Default::default(),
        last_tick_mono: Arc::new(AtomicU64::new(clock::mono_ns())),
        shutdown: stop_rx_tasks,
        started_mono: clock::mono_ns(),
        security: Arc::new(Mutex::new(security::SecurityMonitor::new())),
        fingerprint: watch.view,
        notifier,
        evidence: Default::default(),
        readers: Default::default(),
    };
    let summary = Arc::new(Mutex::new(Summary::default()));
    let mut tasks = JoinSet::new();
    if let Some(rx) = notify_rx {
        tasks.spawn(notify::run_loop(cfg.alerts.clone(), rx, ctx.shutdown.clone()));
    }
    spawn_tasks(&ctx, &summary, &mut tasks);
    if let Some(r) = readiness {
        tasks.spawn(readiness_loop(store.clone(), p.live.clone(), r, ctx.shutdown.clone()));
    }
    let task = watch.task;
    tasks.spawn(supervise("target_watch", ctx.clone(), move |c| watch_loop(c, task.clone())));
    let stamp = store::session_id::stamp_of(&session); // the point names a place (task 0552)
    info!(session = %stamp, "monitor running");

    let end = session_end(p, session, watch.split, stop_rx, ctl_rx).await;
    let reason = end.reason();
    info!(reason, session = %stamp, "stopping session");
    let bundles_until = matches!(end, SessionEnd::Stop(_)).then(|| {
        crate::service_notice::stopping();
        std::time::Instant::now() + p.bundle_wait
    });
    let _ = stop_tx.send(true);
    let closed = with_watchdog(async {
        let closed = close(tasks, store, summary, ctx, reason).await;
        if let Some(until) = bundles_until {
            finish_bundles(cfg.data_dir.clone(), until.saturating_duration_since(std::time::Instant::now())).await;
        }
        closed
    })
    .await;
    match (&end, closed) {
        (_, Ok(())) => {}
        (SessionEnd::Stop(_), Err(e)) => return Err(e),
        (SessionEnd::Switch(..) | SessionEnd::NetworkChanged { .. }, Err(e)) => error!("closing the session failed: {e:#}"),
    }
    Ok(end)
}

/// Tells the service manager that the service is ready, and waits for what ends the session.
/// "Ready" comes when the surface listens or gave up (task 0830): a command after `systemctl start`
/// finds the web server. The measurement runs already, and an end of the session ends this wait too.
async fn session_end(
    p: &Process,
    session: String,
    mut split: oneshot::Receiver<NetworkChange>,
    stop_rx: &mut mpsc::Receiver<&'static str>,
    ctl_rx: &mut mpsc::Receiver<control::Command>,
) -> SessionEnd {
    // Biased: a stop, then a switch, win over a split ready in the same poll (review r2 f2), so no
    // network session opens only to close at once. The split dies with this session.
    let end = async {
        tokio::select! {
            biased;
            r = stop_rx.recv() => SessionEnd::Stop(r.unwrap_or("stop")),
            Some(control::Command::StartSession { req, reply }) = ctl_rx.recv() => SessionEnd::Switch(req, reply),
            Ok(change) = &mut split => SessionEnd::NetworkChanged { previous: session, change },
        }
    };
    tokio::pin!(end);
    // Biased: no "ready" after a stop.
    tokio::select! {
        biased;
        end = &mut end => return end,
        () = p.surface.over() => crate::service_notice::ready(),
    }
    end.await
}

/// [`open_store`]. When it fails and no switch waits for the answer, the run ends: it waits for the
/// bundles of the session that closed a moment ago, as a stop does (task 0610).
async fn open_or_end(
    p: &Process,
    params: &SessionRequest,
    start: &SessionStart,
    reply: &mut Option<control::Reply>,
) -> anyhow::Result<Opened> {
    let opened = open_store(p, params, start, reply).await;
    if opened.is_err() && reply.is_none() {
        crate::service_notice::stopping();
        with_watchdog(finish_bundles(p.cfg.data_dir.clone(), p.bundle_wait)).await;
    }
    opened
}

/// What `open_store` opened: the session id, its store, the network fingerprint and the targets at
/// start.
struct Opened {
    session: String,
    store: Arc<StoreHandle>,
    init_fp: Option<NetworkFingerprint>,
    targets: Vec<PathTarget>,
    /// The start check results, after the one written at the open ([`readiness_loop`]).
    readiness: Option<SessionReadiness>,
}

/// What the session reads its readiness from: the results of the process, and a check of its own
/// that it waits for first (the newest level is of the network before a change, task 0481 f2).
struct SessionReadiness {
    feed: ReadinessFeed,
    own: Option<NewCheck>,
    /// [`Process::level_stale`]: the own check clears it when it ends with a level.
    stale: Arc<AtomicBool>,
}

/// Records a readiness level (task 0461): the event in the session, the value in the live state
/// for the tick (no file read there).
fn record_readiness(store: &StoreHandle, live: &Live, level: StartReadiness) {
    live.update(|s| s.readiness = Some(level));
    store.send(Record::Event(EventKind::Readiness { level }));
}

/// Next to `Start`: the readiness of a start check that already ended (a session switch, a restart
/// of the run). Else the check is still running, and [`readiness_loop`] writes it when it ends.
/// After a network change, no session writes it (also one that a switch or the fallback after a
/// failed switch opens) until a check of the network of now ends with a level: the check ran on
/// the network before, and its path items (`wifi_not_connected`) can be wrong here. The session
/// waits for a check of its own; until then its level is unknown (task 0481 f2, r1 f1).
fn readiness_at_open(p: &Process, store: &StoreHandle) -> Option<SessionReadiness> {
    let mut feed = p.readiness.clone()?;
    let level = *feed.borrow_and_update();
    let stale = p.level_stale.clone();
    if stale.load(Ordering::SeqCst) {
        return Some(SessionReadiness { feed, own: p.new_check.clone(), stale });
    }
    if let Some(level) = level {
        record_readiness(store, &p.live, level);
    }
    Some(SessionReadiness { feed, own: None, stale })
}

/// Records each start check that ends during the session (the first one ends a few seconds after
/// the start; a repeat after a dead path, task 0449; one that a person asks for). With a check of
/// its own, that one first: a check that ends before it began on the network before.
async fn readiness_loop(store: Arc<StoreHandle>, live: Live, r: SessionReadiness, mut stop: watch::Receiver<bool>) {
    let SessionReadiness { mut feed, own, stale } = r;
    if let Some(check) = own {
        tokio::select! {
            level = check.start() => {
                if let Some(level) = level {
                    stale.store(false, Ordering::SeqCst);
                    record_readiness(&store, &live, level);
                }
                feed.mark_unchanged(); // its level is in the feed too: written once
            }
            _ = stop.wait_for(|s| *s) => return,
        }
    }
    loop {
        tokio::select! {
            r = feed.changed() => {
                if r.is_err() {
                    return;
                }
                let level = *feed.borrow_and_update();
                if let Some(level) = level {
                    record_readiness(&store, &live, level);
                }
            }
            r = stop.changed() => {
                if r.is_err() || *stop.borrow() {
                    return;
                }
            }
        }
    }
}

/// Chooses the session, resets `live`, opens the store and writes the start records. `note` is the
/// note of a session that a network change opened during the run.
async fn open_store(
    p: &Process,
    params: &SessionRequest,
    start: &SessionStart,
    reply: &mut Option<control::Reply>,
) -> anyhow::Result<Opened> {
    let cfg = &p.cfg;
    let live = &p.live;
    // The targets first: the start rule compares them with the stored session (design §4).
    let ifaces = p.ifaces.get();
    let now_targets = read_targets(&ifaces, cfg);
    let choice = choose_session(&cfg.data_dir, params, start.new_session, &p.config_json, &now_targets);
    let session = choice.id.clone();
    let init_fp = initial_fingerprint(&ifaces, cfg);
    let meta = SessionMeta {
        v: SCHEMA_VERSION,
        session: session.clone(),
        started: choice.started.unwrap_or_else(chrono::Utc::now),
        host: lw_sense::host::host_name().unwrap_or_else(|| "unknown".into()),
        version: env!("CARGO_PKG_VERSION").into(),
        point: params.point.clone(),
        label: params.label.clone(),
        note: params.note.clone(),
        config: p.config_json.clone(),
        host_id: host::stable_host_id(),
        tz_offset_s: Some(chrono::Local::now().offset().local_minus_utc()),
        // The same reading as the host samples (task 0544): a daemon that cannot be asked is unknown.
        clock_synced: tokio::task::spawn_blocking(host::clock_synced).await.ok().flatten(),
        network: init_fp.clone(),
        targets: choice.targets.clone(),
        signals: None,
        adapters: Vec::new(), // `adapters::adapters_loop` reads them: the start does not wait
    };
    // Same `Live` object (the web keeps its clone and the feed), fresh contents.
    live.update(|s| {
        *s = LiveSnapshot::default();
        s.session = Some(meta.clone());
        s.started = Some(meta.started);
        for (n, r) in ifaces.iter() {
            s.ifaces.insert(n.clone(), IfaceLive { name: n.clone(), role: Some(*r), ..Default::default() });
        }
    });
    // Asked at each retention pass: NTP often syncs after the start, and age deletion waits for it.
    let synced = Arc::new(|| lw_sense::host::clock_synced() == Some(true));
    let (store, info) = store::open(&cfg.data_dir, meta, &cfg.storage, live.clone(), synced).await?;
    if let Ok(q) = crate::heavy_queue::shared() {
        store.set_heavy_queue(q.submitter()); // the age job of `stable` (ADR 0013 D3 guard 4)
    }
    if let Some(r) = reply.take() {
        if let Err(e) = control::save(&cfg.data_dir, params) {
            warn!("cannot save {}: {e}; a restart goes back to the earlier point", control::CONTROL_FILE);
        }
        let _ = r.send(Ok(session.clone()));
    }
    // A continued session keeps its stored meta.json: add what this start filled.
    store.set_targets(choice.targets.clone());
    let store = Arc::new(store);
    store.send(Record::Event(EventKind::Start {
        version: env!("CARGO_PKG_VERSION").into(),
        gap_s: info.gap_s,
        boot_id: clock::boot_id(),
        prev_boot_id: info.prev_boot_id.clone(),
    }));
    let readiness = readiness_at_open(p, &store);
    if let Some(g) = info.gap_s {
        warn!(gap_s = g, "previous run of this session stopped; gap recorded");
    }
    if !choice.config_changes.is_empty() {
        info!(sections = ?choice.config_changes, "session continued with changed settings that do not affect the measurement");
        store.send(Record::Event(EventKind::Note { text: format!("config changed: {}", choice.config_changes.join(", ")) }));
    }
    for text in [choice.network_note, start.note.clone()].into_iter().flatten().chain(p.ifaces.notes()) {
        // The stored note keeps the interface name; the line has its alias (task 0560).
        warn!("{}", alias_mac_names(&session_choice::journal_note(&text)));
        store.send(Record::Event(EventKind::Note { text }));
    }
    Ok(Opened { session, store, init_fp, targets: choice.targets, readiness })
}

/// Starts the supervised tasks of a session that its configuration enables.
pub(crate) fn spawn_tasks(ctx: &Ctx, summary: &Arc<Mutex<Summary>>, tasks: &mut JoinSet<()>) {
    let cfg = &ctx.cfg;
    {
        let s = summary.clone();
        tasks.spawn(supervise("probe", ctx.clone(), move |c| tick_loop(c, s.clone())));
    }
    // Auto mode can add a Wi-Fi path during the run (task 0457): `wifi_tasks_wanted`.
    if wifi_tasks_wanted(ctx) {
        tasks.spawn(supervise("wifi", ctx.clone(), wifi_loop));
        if cfg.intervals.scan_s > 0 {
            tasks.spawn(supervise("wifi_scan", ctx.clone(), wifi_scan_loop));
        }
        tasks.spawn(supervise("wifi_events", ctx.clone(), wifi_events_loop));
        // Also with `scan_s = 0`: the scans of other programs (task 0220, H6).
        tasks.spawn(supervise("scan_events", ctx.clone(), scan_events_loop));
    }
    if cfg.intervals.host_s > 0 {
        tasks.spawn(supervise("host", ctx.clone(), host_loop));
        tasks.spawn(supervise("counters", ctx.clone(), counters_task::counters_loop)); // task 0437 item 9: host lines too
    }
    if cfg.targets.isp_hop.is_none() && cfg.targets.isp_hop_auto {
        tasks.spawn(supervise("isp_discovery", ctx.clone(), isp_loop));
    }
    if cfg.speed.enabled {
        tasks.spawn(supervise("speed", ctx.clone(), speed_loop));
    }
    if cfg.router.enabled && cfg.router.upnp {
        tasks.spawn(supervise("router", ctx.clone(), router_loop));
    }
    if cfg.intervals.lan_s > 0 {
        tasks.spawn(supervise("lan", ctx.clone(), lan_loop));
    }
    if ctx.hot_add.is_some() {
        tasks.spawn(supervise("hot_add", ctx.clone(), crate::hot_add::hot_add_loop)); // task 0434: auto mode only
    }
    tasks.spawn(supervise("heartbeat", ctx.clone(), heartbeat_loop));
    tasks.spawn(supervise("security", ctx.clone(), security_loop));
    tasks.spawn(supervise("rtnl", ctx.clone(), crate::rtnl_task::rtnl_loop));
    tasks.spawn(supervise("lease", ctx.clone(), lease_loop));
    tasks.spawn(supervise("sentinels", ctx.clone(), crate::sentinels_task::sentinels_loop));
    if journal_wanted(cfg) {
        tasks.spawn(supervise("journal", ctx.clone(), crate::journal_task::journal_loop)); // task 0431: level diagnose only
    }
    tasks.spawn(supervise("daily", ctx.clone(), crate::daily_task::daily_loop)); // ADR 0013 D6: jobs go to the heavy queue
    tasks.spawn(supervise("level", ctx.clone(), crate::level_task::level_loop)); // task 0431
    tasks.spawn(supervise("mark", ctx.clone(), crate::mark_intake::mark_loop)); // task 0428
    tasks.spawn(supervise("escalate", ctx.clone(), crate::escalate_task::escalate_loop)); // task 0432: once a day
    if cfg.alerts.enabled && cfg.alerts.digest != config::AlertDigest::Off {
        tasks.spawn(supervise("digest", ctx.clone(), crate::digest_task::digest_loop)); // task 0429: opt-in
    }
    tasks.spawn(supervise("managers", ctx.clone(), crate::managers_task::managers_loop)); // task 0426: every level
    tasks.spawn(supervise("adapters", ctx.clone(), adapters::adapters_loop)); // task 0662
    tasks.spawn(supervise("readers", ctx.clone(), crate::reader_state::readers_loop)); // task 0667
    crate::public_addr_task::spawn(ctx, tasks); // task 0225: opt-in (`targets.stun`)
}

/// The journal task runs only at a level that reads the journal (task 0431: `diagnose`).
pub(crate) fn journal_wanted(cfg: &config::Config) -> bool {
    config::evidence::Sources::sources(cfg.evidence.level).journal
}

/// Stops the tasks within a bounded time, writes the stop record and closes the store.
async fn close(
    mut tasks: JoinSet<()>,
    store: Arc<StoreHandle>,
    summary: Arc<Mutex<Summary>>,
    ctx: Ctx,
    reason: &'static str,
) -> anyhow::Result<()> {
    // Give tasks a bounded time to finish (speed test or scan may be in flight).
    let _ = tokio::time::timeout(Duration::from_secs(10), async { while tasks.join_next().await.is_some() {} }).await;
    tasks.abort_all();
    while tasks.join_next().await.is_some() {}

    store.send(Record::Event(EventKind::Stop { reason: reason.into() }));
    let summary_json = summary.lock().unwrap_or_else(|e| e.into_inner()).to_json(&ctx);
    drop(ctx);
    // A blocking thread (scan, speed test) may still hold a handle. Closing a clone stops
    // the writer and releases the data-dir lock anyway; that thread's records are dropped.
    let handle = Arc::try_unwrap(store).unwrap_or_else(|arc| {
        warn!("store still referenced at session end; closing anyway");
        (*arc).clone()
    });
    handle.close(summary_json).await
}

#[cfg(test)]
#[path = "tests/b3_readiness_open.rs"]
mod b3_readiness_open;
#[cfg(test)]
#[path = "tests/close_bundles.rs"]
mod close_bundles;

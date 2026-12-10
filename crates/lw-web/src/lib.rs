//! Web UI and JSON API (axum 0.7).
//!
//! The page and its script/style are embedded with `include_str!` and use no external
//! resources, so the UI works on a LAN without internet. Live data comes from
//! [`Live`]; history comes from session files read on blocking threads with limits.
//! A slow client never blocks the monitor: the live feed is a broadcast channel and
//! lagging SSE clients skip records.

// The root of the crate `lw-web` (ADR 0007): a surface. The crates below it keep the paths
// they had in the root crate.
use lw_core::{analyze, compare, verdict};
use lw_live::{self as live, agg};
use lw_run::control;
use lw_support_report as support_report;
use {lw_model as model, lw_router as router, lw_session as session, lw_site as site, lw_store as store};

mod access;
mod api;
mod guests;
pub mod limits;
mod pairing;
mod pairing_pages;
mod pairing_routes;
mod signin;
mod start_check;
mod token;
mod token_guard;

pub use guests::{GuestEntry, GuestList, GuestsRead, GuestsStore};
pub use start_check::{
    CheckLevel, CheckRun, FirstRun, LineLevel, Recheck, StartCheck, StartCheckFeed, StartCheckItem, StartCheckLine, StartCheckPhase,
};
pub use token::{TokenFile, TokenRead, TokenReader};

use crate::control::ControlHandle;
use crate::live::Live;
use crate::site::Site;
use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use std::future::Future;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::OwnedSemaphorePermit;
use tokio::sync::watch;

const INDEX_HTML: &str = include_str!("../../../src/web/ui/index.html");
const STYLE_CSS: &str = include_str!("../../../src/web/ui/style.css");

/// The UI script: ES modules compiled from TypeScript (src/web/ui/src, `npm run build`).
/// The compiled files are committed, so building the binary needs no Node. Served at
/// `/js/<name>`; index.html loads `main.js`, which imports the others by relative path.
/// Only names in this table are served (no file system access, no path traversal).
const UI_MODULES: &[(&str, &str)] = &[
    ("audit.js", include_str!("../../../src/web/ui/dist/audit.js")),
    ("cards.js", include_str!("../../../src/web/ui/dist/cards.js")),
    ("chart_draw.js", include_str!("../../../src/web/ui/dist/chart_draw.js")),
    ("client.js", include_str!("../../../src/web/ui/dist/client.js")),
    ("dom.js", include_str!("../../../src/web/ui/dist/dom.js")),
    ("escalate.js", include_str!("../../../src/web/ui/dist/escalate.js")), // task 0432
    ("events.js", include_str!("../../../src/web/ui/dist/events.js")),
    ("evidence.js", include_str!("../../../src/web/ui/dist/evidence.js")),
    ("first_run.js", include_str!("../../../src/web/ui/dist/first_run.js")),
    ("format.js", include_str!("../../../src/web/ui/dist/format.js")),
    ("i18n.js", include_str!("../../../src/web/ui/dist/i18n.js")),
    ("live.js", include_str!("../../../src/web/ui/dist/live.js")),
    ("locale_en.js", include_str!("../../../src/web/ui/dist/locale_en.js")),
    ("locale_uk.js", include_str!("../../../src/web/ui/dist/locale_uk.js")),
    ("mac.js", include_str!("../../../src/web/ui/dist/mac.js")),
    ("main.js", include_str!("../../../src/web/ui/dist/main.js")),
    ("mark.js", include_str!("../../../src/web/ui/dist/mark.js")), // task 0428
    ("measure.js", include_str!("../../../src/web/ui/dist/measure.js")),
    ("now.js", include_str!("../../../src/web/ui/dist/now.js")),
    ("playbooks.js", include_str!("../../../src/web/ui/dist/playbooks.js")), // task 0433
    ("points.js", include_str!("../../../src/web/ui/dist/points.js")),
    ("problem.js", include_str!("../../../src/web/ui/dist/problem.js")), // task 0433
    ("report.js", include_str!("../../../src/web/ui/dist/report.js")),
    ("sessions.js", include_str!("../../../src/web/ui/dist/sessions.js")),
    ("site.js", include_str!("../../../src/web/ui/dist/site.js")),
    ("site_draw.js", include_str!("../../../src/web/ui/dist/site_draw.js")),
    ("site_geom.js", include_str!("../../../src/web/ui/dist/site_geom.js")),
    ("site_live.js", include_str!("../../../src/web/ui/dist/site_live.js")),
    ("site_zoom.js", include_str!("../../../src/web/ui/dist/site_zoom.js")),
    ("spectrum.js", include_str!("../../../src/web/ui/dist/spectrum.js")),
    ("state.js", include_str!("../../../src/web/ui/dist/state.js")),
    ("stats.js", include_str!("../../../src/web/ui/dist/stats.js")),
    ("status.js", include_str!("../../../src/web/ui/dist/status.js")),
    ("support.js", include_str!("../../../src/web/ui/dist/support.js")),
    ("system.js", include_str!("../../../src/web/ui/dist/system.js")),
    ("timeline.js", include_str!("../../../src/web/ui/dist/timeline.js")),
    ("timeline_draw.js", include_str!("../../../src/web/ui/dist/timeline_draw.js")),
    ("timeline_lan.js", include_str!("../../../src/web/ui/dist/timeline_lan.js")),
    ("timeline_overlay.js", include_str!("../../../src/web/ui/dist/timeline_overlay.js")),
    ("tips.js", include_str!("../../../src/web/ui/dist/tips.js")),
    ("topology.js", include_str!("../../../src/web/ui/dist/topology.js")),
    ("ui.js", include_str!("../../../src/web/ui/dist/ui.js")),
    ("wifi.js", include_str!("../../../src/web/ui/dist/wifi.js")),
];

async fn ui_module(axum::extract::Path(name): axum::extract::Path<String>) -> Response {
    match UI_MODULES.iter().find(|(n, _)| *n == name) {
        Some((_, body)) => asset("text/javascript; charset=utf-8", body),
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

/// Time open connections get to finish after shutdown before the server stops anyway.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(crate) struct AppState {
    pub live: Live,
    pub data_dir: Arc<PathBuf>,
    pub site: Option<Arc<Site>>,
    /// Becomes true on shutdown; ends SSE streams.
    pub stop: watch::Receiver<bool>,
    /// The access token: `[web] token`, or the token file read again when it changes (task 0440).
    pub tokens: Arc<token::Tokens>,
    /// Limits concurrent history reads from disk: they share the blocking thread pool
    /// with the store writer, which must never starve.
    pub disk: Arc<tokio::sync::Semaphore>,
    /// Limits concurrent live (SSE) streams.
    pub sse: Arc<tokio::sync::Semaphore>,
    /// The part of [`Self::sse`] that readers who are not the owner may use (should 6).
    pub sse_guest: Arc<tokio::sync::Semaphore>,
    /// Results of history reads, keyed by the state of the files they were built from.
    pub history: Arc<std::sync::Mutex<api::HistoryCache>>,
    /// Session switching (None when the monitor does not accept commands, e.g. in tests).
    pub control: Option<ControlHandle>,
    /// Time of the last accepted switch (rate limit).
    pub last_switch: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    /// Per-session facts (meta, last heartbeat, summary), reused while the files are unchanged.
    pub index: Arc<std::sync::Mutex<api::SessionIndex>>,
    /// Cached per-session analyzer reports, keyed by stream file stamps.
    pub reports: Arc<std::sync::Mutex<api::ReportCache>>,
    /// The running session, read incrementally for the report.
    pub running: Arc<std::sync::Mutex<api::RunningSession>>,
    /// Serialises report analyses so parallel viewers share one result.
    pub report_build: Arc<tokio::sync::Mutex<()>>,
    /// Cached result of the most recent passive/active router audit.
    pub router_audit: Arc<tokio::sync::Mutex<Option<crate::router::RouterAudit>>>,
    /// Time of the last active router probe (rate limit).
    #[cfg_attr(not(feature = "router-audit"), expect(dead_code, reason = "used by the router-audit routes"))]
    pub last_probe: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    /// Time of the last CVE lookup (rate limit).
    #[cfg_attr(not(feature = "cve"), expect(dead_code, reason = "used by the cve route"))]
    pub last_cve: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
    /// Optional explicit UPnP IGD URL from `[router] upnp_url`.
    #[cfg_attr(not(feature = "router-audit"), expect(dead_code, reason = "used by the router-audit routes"))]
    pub router_upnp_url: Option<Arc<str>>,
    /// Optional NVD API key from `[router] nvd_api_key`.
    #[cfg_attr(not(feature = "cve"), expect(dead_code, reason = "used by the cve route"))]
    pub nvd_api_key: Option<Arc<str>>,
    /// Read access without a token (see [`WebRouterOpts::open_view`]).
    pub open_view: bool,
    /// The browsers that wait for the owner's approval (task 0443): memory only.
    pub pairing: Arc<std::sync::Mutex<pairing::Pairing>>,
    /// The guest (view-only) credentials (task 0443 step 3).
    pub guests: Arc<guests::Guests>,
    /// Wrong tokens per peer (release security review should 1).
    pub wrong_tokens: Arc<token_guard::TokenGuard>,
    /// The start check of the service (task 0419).
    pub start_check: Option<StartCheckFeed>,
    /// Time of the last accepted "Check again" (rate limit).
    pub last_check: Arc<std::sync::Mutex<Option<std::time::Instant>>>,
}

impl AppState {
    /// The state of a server with empty caches.
    pub(crate) fn new(
        live: Live,
        data_dir: PathBuf,
        site: Option<Arc<Site>>,
        token: Option<String>,
        control: Option<ControlHandle>,
        opts: WebRouterOpts,
        stop: watch::Receiver<bool>,
    ) -> Self {
        Self {
            live,
            data_dir: Arc::new(data_dir),
            site,
            stop,
            tokens: Arc::new(token::Tokens::new(token, opts.token_file.clone())),
            disk: Arc::new(tokio::sync::Semaphore::new(MAX_DISK_READS)),
            sse: Arc::new(tokio::sync::Semaphore::new(MAX_SSE)),
            sse_guest: Arc::new(tokio::sync::Semaphore::new(MAX_SSE - limits::LIVE_OWNER_SLOTS)),
            history: Arc::default(),
            control,
            last_switch: Arc::default(),
            index: Arc::default(),
            reports: Arc::default(),
            running: Arc::default(),
            report_build: Arc::default(),
            router_audit: Arc::default(),
            last_probe: Arc::default(),
            last_cve: Arc::default(),
            router_upnp_url: opts.upnp_url.map(Arc::from),
            nvd_api_key: opts.nvd_api_key.map(Arc::from),
            open_view: opts.open_view,
            pairing: Arc::default(),
            guests: Arc::new(guests::Guests::new(opts.guests)),
            wrong_tokens: Arc::new(token_guard::TokenGuard::new()),
            start_check: opts.start_check,
            last_check: Arc::default(),
        }
    }
}

/// Who asks (role table: ADR 0017). The guard adds it to every request that reaches a handler.
/// `Access::Open` (no token) gives `Owner` to every request, as before (control stays off).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// The owner token (bearer, cookie or `?token=`).
    Owner,
    /// A guest cookie: GET and HEAD only, never an owner-only route (the guard refuses the rest).
    View,
    /// No credential (`view = "open"` reads, the sign-in and pairing pages).
    Anonymous,
}

impl Role {
    pub(crate) fn owner(self) -> bool {
        self == Self::Owner
    }
}

/// The hash of the guest secret of a `View` request (None for every other role): an open live
/// stream ends when it is revoked. The guard adds it to every request that reaches a handler.
#[derive(Clone, Debug)]
pub(crate) struct GuestKey(pub Option<Arc<str>>);

/// The address of the client (unspecified when unknown). The guard adds it to every request.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Peer(pub std::net::IpAddr);

/// Optional router diagnostic settings passed from `[router]` config.
#[derive(Clone, Default)]
pub struct WebRouterOpts {
    pub upnp_url: Option<String>,
    pub nvd_api_key: Option<String>,
    /// `[web] view = "open"`: GET requests need no token; everything else still does.
    pub open_view: bool,
    /// The token file, used when no config token is given (task 0440).
    pub token_file: Option<TokenFile>,
    /// The start check of the service (task 0419). None: the status has no `first_run` card.
    pub start_check: Option<StartCheckFeed>,
    /// The guests file (task 0443 step 3). None: no view-only access in this process.
    pub guests: Option<GuestsStore>,
}

/// Concurrent history reads.
const MAX_DISK_READS: usize = 2;
/// Concurrent SSE clients; [`limits::LIVE_OWNER_SLOTS`] of them only for the owner.
const MAX_SSE: usize = 16;

/// Serves the UI and API on `listen` until `shutdown` completes. Tests only: the binary calls
/// [`serve_with_router`].
///
/// Returns an error when the address cannot be bound (the caller logs it and the
/// monitor keeps running).
#[cfg(test)]
pub async fn serve(
    listen: SocketAddr,
    live: Live,
    data_dir: PathBuf,
    site: Option<Arc<Site>>,
    token: Option<String>,
    control: Option<ControlHandle>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    serve_with_router(listen, live, data_dir, site, token, control, WebRouterOpts::default(), shutdown).await
}

/// Serves the UI and API on `listen` with router diagnostics options until `shutdown` completes.
#[expect(clippy::too_many_arguments, reason = "the server settings are passed one by one; a struct is not worth it yet")]
pub async fn serve_with_router(
    listen: SocketAddr,
    live: Live,
    data_dir: PathBuf,
    site: Option<Arc<Site>>,
    token: Option<String>,
    control: Option<ControlHandle>,
    opts: WebRouterOpts,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(listen).await.map_err(|e| anyhow::anyhow!("web: cannot listen on {listen}: {e}"))?;
    serve_on_with_opts(listener, live, data_dir, site, token, control, opts, shutdown).await
}

#[cfg(test)]
pub(crate) async fn serve_on(
    listener: TcpListener,
    live: Live,
    data_dir: PathBuf,
    site: Option<Arc<Site>>,
    token: Option<String>,
    control: Option<ControlHandle>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    serve_on_with_opts(listener, live, data_dir, site, token, control, WebRouterOpts::default(), shutdown).await
}

#[expect(clippy::too_many_arguments, reason = "the server settings are passed one by one; a struct is not worth it yet")]
pub(crate) async fn serve_on_with_opts(
    listener: TcpListener,
    live: Live,
    data_dir: PathBuf,
    site: Option<Arc<Site>>,
    token: Option<String>,
    control: Option<ControlHandle>,
    opts: WebRouterOpts,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let (stop_tx, stop_rx) = watch::channel(false);
    let state = AppState::new(live, data_dir, site, token, control, opts, stop_rx.clone());
    if let Ok(listen) = listener.local_addr() {
        log_access(listen, &state);
    }
    tokio::spawn(api::sweep_idle(Arc::downgrade(&state.running), stop_rx.clone()));
    let stop_then_grace = async move {
        shutdown.await;
        let _ = stop_tx.send(true);
        tokio::time::sleep(SHUTDOWN_GRACE).await;
    };
    tokio::select! {
        () = serve_capped(listener, router(state), stop_rx) => Ok(()),
        () = stop_then_grace => {
            tracing::warn!("web: connections still open at shutdown, stopping anyway");
            Ok(())
        }
    }
}

/// Serves `app` on `listener` with at most [`limits::MAX_CONNECTIONS`] open connections and the
/// header timeout [`limits::HEADER_READ_TIMEOUT`] (release arch review C f3): `axum::serve` has
/// neither. Returns when `stop` is true and every connection has closed.
async fn serve_capped(mut listener: TcpListener, app: Router, mut stop: watch::Receiver<bool>) {
    let slots = Arc::new(tokio::sync::Semaphore::new(limits::MAX_CONNECTIONS));
    loop {
        // axum's accept logs an accept error (EMFILE too) and tries again after 1 s.
        let (tcp, peer) = tokio::select! {
            c = axum::serve::Listener::accept(&mut listener) => c,
            _ = stop.wait_for(|v| *v) => break,
        };
        match slots.clone().try_acquire_owned() {
            Ok(slot) => drop(tokio::spawn(serve_conn(tcp, peer, app.clone(), stop.clone(), slot))),
            Err(_) => tracing::debug!(%peer, "web: connection limit reached, connection closed"),
        }
    }
    let _ = slots.acquire_many(limits::MAX_CONNECTIONS as u32).await;
}

/// One HTTP/1.1 connection; `_slot` frees its place in the connection limit when it ends.
async fn serve_conn(tcp: TcpStream, peer: SocketAddr, app: Router, mut stop: watch::Receiver<bool>, _slot: OwnedSemaphorePermit) {
    let svc = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
        req.extensions_mut().insert(axum::extract::ConnectInfo(peer));
        tower_service::Service::call(&mut app.clone(), req.map(axum::body::Body::new))
    });
    let conn = hyper::server::conn::http1::Builder::new()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(limits::HEADER_READ_TIMEOUT)
        .serve_connection(hyper_util::rt::TokioIo::new(tcp), svc);
    let mut conn = std::pin::pin!(conn);
    tokio::select! {
        _ = conn.as_mut() => return,
        _ = stop.wait_for(|v| *v) => conn.as_mut().graceful_shutdown(),
    }
    let _ = conn.await;
}

/// One line on the access rule at start, and a warning when everyone on the network can read the UI.
fn log_access(listen: SocketAddr, st: &AppState) {
    let access = st.tokens.access();
    let note = match access {
        token::Access::Token(_) => " (token required)",
        token::Access::Locked => " (sign-in page only: the token file is not valid)",
        token::Access::Open => "",
    };
    tracing::info!("web: UI on http://{listen}/{note}");
    if matches!(access, token::Access::Open) && !listen.ip().is_loopback() {
        tracing::warn!("web: listening on {listen} without a token: everyone on this network can read the UI");
    }
    if !matches!(access, token::Access::Token(_)) && st.control.is_some() {
        tracing::info!("web: measurement control is off; set a web token to switch sessions from the UI");
    }
}

pub(crate) fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(|| async { asset("text/html; charset=utf-8", INDEX_HTML) }))
        .route("/index.html", get(|| async { asset("text/html; charset=utf-8", INDEX_HTML) }))
        .route("/js/{name}", get(ui_module))
        .route("/style.css", get(|| async { asset("text/css; charset=utf-8", STYLE_CSS) }))
        .route("/signin", get(signin::show).post(signin::submit).layer(axum::extract::DefaultBodyLimit::max(api::CONTROL_BODY_LIMIT)))
        .route("/signin.css", get(signin::style))
        .route("/signin.js", get(pairing_routes::script))
        .route("/signin/pair/status", get(pairing_routes::status))
        .route("/signin/pair/done", get(pairing_routes::done))
        .route(
            "/pair",
            get(pairing_routes::allow_get)
                .post(pairing_routes::allow_post)
                .layer(axum::extract::DefaultBodyLimit::max(api::CONTROL_BODY_LIMIT)),
        )
        .merge(api::routes())
        .fallback(|| async { (StatusCode::NOT_FOUND, "not found") })
        .layer(axum::middleware::from_fn_with_state(state.clone(), access::guard))
        .with_state(state)
}

fn asset(content_type: &'static str, body: &'static str) -> Response {
    let mut r = body.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    r
}

#[cfg(test)]
mod demo;
#[cfg(test)]
mod evidence_tests; // task 0427 part b
#[cfg(test)]
mod fs_web_tests;
#[cfg(test)]
mod guest_tests;
#[cfg(test)]
mod guest_trace_tests; // task 0483 f1
#[cfg(test)]
mod mark_tests; // task 0428
#[cfg(test)]
mod pairing_route_tests;
#[cfg(test)]
mod pairing_tests;
#[cfg(test)]
mod signin_tests;
#[cfg(test)]
mod start_check_tests;
#[cfg(test)]
mod test_util;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod token_file_tests;
#[cfg(test)]
mod token_guard_tests; // task 0493 S1

//! Wiring between the service `lw-run` and the surface `lw-web`. `run` imports no surface, so the
//! binary gives it the web server as its frontend.

use lw_config::credentials::{self, FileToken};
use lw_config::guests::{self, Guest, GuestsFile, GuestsRead, Kind};
use lw_config::home::{self, HomeRead};
use lw_config::{Config, TokenSource, ViewAccess};
use lw_model::HomeRecord;
use lw_run::{Frontend, NewCheck, StartFrontend};
use lw_store::session_id::journal_error;
use lw_web as web;
use std::path::Path;
use std::time::Duration;
use tokio::net::TcpListener;

pub(crate) mod port;

/// The web UI without a start check.
#[cfg(test)]
pub(crate) fn web_frontend(cfg: &Config) -> StartFrontend {
    web_frontend_with(cfg, None, None)
}

/// The web UI on a port that the test holds from the start: no other program can take it (task 0828).
#[cfg(test)]
pub(crate) fn web_frontend_on(cfg: &Config, start_check: Option<web::StartCheckFeed>, held: TcpListener) -> StartFrontend {
    frontend(cfg, start_check, None, Some(held))
}

/// The web UI as the frontend of `run`. A port conflict must not stop monitoring: the error is
/// logged, the monitor goes on, and the port is tried again ([`port::listen`]).
/// `new_check` runs when the server starts after a failed try: the check at the start saw the port busy.
pub(crate) fn web_frontend_with(cfg: &Config, start_check: Option<web::StartCheckFeed>, new_check: Option<NewCheck>) -> StartFrontend {
    frontend(cfg, start_check, new_check, None)
}

/// `held`: a listener that is open already. None: the server takes the port of the config.
fn frontend(
    cfg: &Config,
    start_check: Option<web::StartCheckFeed>,
    new_check: Option<NewCheck>,
    held: Option<TcpListener>,
) -> StartFrontend {
    let path = Path::new(credentials::CREDENTIALS_PATH);
    let plan = cfg.web.resolve(&credentials::read(path));
    let (listen, token) = (plan.listen, cfg.web.token.clone());
    // Without a config token the web layer reads the file again when it changes (no restart).
    let token_file = (plan.source != TokenSource::Config).then(|| web::TokenFile {
        path: path.to_path_buf(),
        recheck: Duration::from_secs(web::limits::TOKEN_FILE_RECHECK_S),
        read: read_token_file,
        open_if_missing: plan.source == TokenSource::None,
    });
    let router_opts = web::WebRouterOpts {
        upnp_url: cfg.router.upnp_url.clone(),
        nvd_api_key: cfg.router.nvd_api_key.clone(),
        open_view: cfg.web.view == ViewAccess::Open,
        token_file,
        start_check,
        guests: Some(guests_store(&cfg.data_dir)),
        home: Some(home_store(&cfg.data_dir, cfg.intervals.scan_s)),
    };
    Box::new(move |f: Frontend| {
        tokio::spawn(async move {
            let mut held = held;
            let open = || {
                let held = held.take();
                async move {
                    match held {
                        Some(l) => Ok(l),
                        None => web::bind(listen).await,
                    }
                }
            };
            let mut stop_rx = f.stop;
            let Some(port::Taken { listener, late }) = port::listen(open, f.starting, stop_rx.clone()).await else { return };
            if let Some(check) = new_check.filter(|_| late) {
                tokio::spawn(check.start()); // beside the server: the check asks it who holds the port
            }
            let stop = async move {
                let _ = stop_rx.wait_for(|v| *v).await;
            };
            let served = web::serve_on_with_opts(listener, f.live, f.data_dir, f.site, token, Some(f.control), router_opts, stop);
            if let Err(e) = served.await {
                tracing::error!("web UI not available: {e:#}");
            }
        })
    })
}

/// The config reader of the token file, in the form of the web layer (it does not import lw-config).
fn read_token_file(path: &Path) -> web::TokenRead {
    match credentials::read(path) {
        FileToken::Missing => web::TokenRead::Missing,
        FileToken::Good(s) => web::TokenRead::Good(s.expose().to_string()),
        FileToken::Bad(why) | FileToken::NoAccess(why) => web::TokenRead::Bad(why),
    }
}

/// The guests file of the service (`<data_dir>/web-guests.toml`), read again when it changes.
pub(crate) fn guests_store(data_dir: &Path) -> web::GuestsStore {
    web::GuestsStore {
        path: guests::path(data_dir),
        recheck: Duration::from_secs(web::limits::TOKEN_FILE_RECHECK_S),
        read: read_guests,
        write: write_guests,
        check: check_guests,
    }
}

fn to_web(f: GuestsFile) -> web::GuestList {
    let entry = |g: Guest| web::GuestEntry {
        name: g.name,
        kind: match g.kind {
            Kind::Host => web::KeyKind::Host,
            Kind::Full => web::KeyKind::Full,
            Kind::View => web::KeyKind::View,
        },
        secret_sha256: g.secret_sha256,
        created: g.created,
        expires: g.expires,
        last_used: g.last_used,
        made_by: g.made_by,
        label: g.label,
        approved_by: g.approved_by,
    };
    web::GuestList {
        owner: f.owner,
        old_cookie_until: f.old_cookie_until,
        old_cookies_ended: f.old_cookies_ended,
        entries: f.guests.into_iter().map(entry).collect(),
    }
}

fn from_web(l: &web::GuestList) -> GuestsFile {
    let entry = |e: web::GuestEntry| Guest {
        name: e.name,
        kind: match e.kind {
            web::KeyKind::Host => Kind::Host,
            web::KeyKind::Full => Kind::Full,
            web::KeyKind::View => Kind::View,
        },
        secret_sha256: e.secret_sha256,
        created: e.created,
        expires: e.expires,
        last_used: e.last_used,
        made_by: e.made_by,
        label: e.label,
        approved_by: e.approved_by,
    };
    let l = l.clone();
    GuestsFile {
        owner: l.owner,
        old_cookie_until: l.old_cookie_until,
        old_cookies_ended: l.old_cookies_ended,
        guests: l.entries.into_iter().map(entry).collect(),
    }
}

/// The config reader of the guests file, in the form of the web layer. A file this user may not
/// read gives no guest, as a bad one. The web layer logs the reason: it has no data dir (task 0556).
fn read_guests(path: &Path) -> web::GuestsRead {
    match guests::read(path) {
        GuestsRead::Missing => web::GuestsRead::Missing,
        GuestsRead::Good(f) => web::GuestsRead::Good(to_web(f)),
        GuestsRead::Bad(why) | GuestsRead::NoAccess(why) => web::GuestsRead::Bad(journal_error(path, &why)),
    }
}

fn write_guests(path: &Path, l: &web::GuestList) -> Result<(), String> {
    guests::write(path, &from_web(l))
}

fn check_guests(l: &web::GuestList) -> Result<(), String> {
    guests::validate(&from_web(l))
}

/// The record of the home network (`<data_dir>/web-home.toml`), read again when it changes.
/// `scan_s`: `[intervals] scan_s`.
fn home_store(data_dir: &Path, scan_s: u64) -> web::HomeStore {
    web::HomeStore {
        path: home::path(data_dir),
        recheck: Duration::from_secs(web::limits::TOKEN_FILE_RECHECK_S),
        read: read_home,
        write: write_home,
        boot_ns: lw_run::boot_ns,
        scan_s,
        route: Some(lw_run::peer_route),
    }
}

/// The config reader of the home file, in the form of the web layer. A file this user may not read
/// is "off", as a bad one. The web layer logs the reason: it has no data dir (task 0556).
fn read_home(path: &Path) -> web::HomeRead {
    match home::read(path) {
        HomeRead::Missing => web::HomeRead::Missing,
        HomeRead::Good(r) => web::HomeRead::Good(r),
        HomeRead::Bad(why) | HomeRead::NoAccess(why) => web::HomeRead::Bad(journal_error(path, &why)),
    }
}

/// The error goes to the answer of the service and to the terminal: no data dir there either.
fn write_home(path: &Path, r: &HomeRecord) -> Result<(), String> {
    home::write(path, r).map_err(|why| journal_error(path, &why))
}

#[cfg(test)]
mod tests;

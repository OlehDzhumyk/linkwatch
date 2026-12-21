//! Wiring between the service `lw-run` and the surface `lw-web`. `run` imports no surface, so the
//! binary gives it the web server as its frontend.

use lw_config::credentials::{self, FileToken};
use lw_config::guests::{self, GuestsFile, GuestsRead};
use lw_config::{Config, TokenSource, ViewAccess};
use lw_run::{Frontend, StartFrontend};
use lw_store::session_id::journal_error;
use lw_web as web;
use std::path::Path;
use std::time::Duration;

/// The web UI without a start check.
#[cfg(test)]
pub(crate) fn web_frontend(cfg: &Config) -> StartFrontend {
    web_frontend_with(cfg, None)
}

/// The web UI as the frontend of `run`. A port conflict must not stop monitoring: the error is
/// logged and the monitor goes on.
pub(crate) fn web_frontend_with(cfg: &Config, start_check: Option<web::StartCheckFeed>) -> StartFrontend {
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
    };
    Box::new(move |f: Frontend| {
        tokio::spawn(async move {
            let mut stop_rx = f.stop;
            let stop = async move {
                let _ = stop_rx.wait_for(|v| *v).await;
            };
            if let Err(e) = web::serve_with_router(listen, f.live, f.data_dir, f.site, token, Some(f.control), router_opts, stop).await {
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
    let entries = f
        .guests
        .into_iter()
        .map(|g| web::GuestEntry { name: g.name, secret_sha256: g.secret_sha256, created: g.created, made_by: g.made_by })
        .collect();
    web::GuestList { owner: f.owner, entries }
}

/// Every entry of a web list is a view credential: the web layer has no other kind.
fn from_web(l: &web::GuestList) -> GuestsFile {
    let guests = l.entries.iter().map(|e| guests::Guest::view(&e.name, &e.secret_sha256, &e.created, &e.made_by)).collect();
    GuestsFile { owner: l.owner.clone(), guests }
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

#[cfg(test)]
mod tests;

//! Wiring between the service `lw-run` and the surface `lw-web`. `run` imports no surface, so the
//! binary gives it the web server as its frontend.

use lw_config::credentials::{self, FileToken};
use lw_config::{Config, TokenSource, ViewAccess};
use lw_run::{Frontend, StartFrontend};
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
    lw_run::install_daily_builder(lw_run::DailyBuilder { missing: lw_session::daily::missing, build: lw_session::daily::build_and_write });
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

#[cfg(test)]
mod tests;

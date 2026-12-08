//! Wiring between the service `lw-run` and the surface `lw-web`. `run` imports no surface, so the
//! binary gives it the web server as its frontend.

use lw_config::{Config, ViewAccess, credentials};
use lw_run::{Frontend, StartFrontend};
use lw_web as web;
use std::path::Path;

/// The web UI as the frontend of `run`. A port conflict must not stop monitoring: the error is
/// logged and the monitor goes on.
pub(crate) fn web_frontend(cfg: &Config) -> StartFrontend {
    let listen = cfg.web.resolve(&credentials::read(Path::new(credentials::CREDENTIALS_PATH))).listen;
    let token = cfg.web.token.clone();
    let router_opts = web::WebRouterOpts {
        upnp_url: cfg.router.upnp_url.clone(),
        nvd_api_key: cfg.router.nvd_api_key.clone(),
        open_view: cfg.web.view == ViewAccess::Open,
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

#[cfg(test)]
mod tests;

//! Router checks of `check`: optional gateway admin ports and UPnP IGD reachability.

use crate::text::net as t;
use crate::text::report::VALUE;
use crate::{Level, Line, item};
use lw_config::Config;
use std::net::Ipv4Addr;

/// Optional router LAN ports + UPnP IGD reachability.
pub(crate) async fn router_checks(cfg: &Config, gw: Ipv4Addr, out: &mut Vec<Line>) {
    #[cfg(feature = "router-audit")]
    gateway_ports(gw, out).await;
    #[cfg(not(feature = "router-audit"))]
    out.push(item(Level::Ok, t::PORTS_NAME.p(), t::PORTS_SKIPPED.p(), None));
    if cfg.router.enabled && cfg.router.upnp {
        match lw_router::probe_upnp_meta(gw, cfg.router.upnp_url.as_deref()).await {
            Ok(m) => {
                let model = m.model.as_deref().map_or_else(|| t::UPNP_ROUTER.p(), |v| VALUE.arg("v", v));
                let detail = t::UPNP_OK
                    .arg("vendor", m.vendor.as_deref().unwrap_or("IGD"))
                    .sub("model", model)
                    .arg("status", m.wan_status.as_deref().unwrap_or("ok"));
                out.push(item(Level::Ok, t::UPNP_NAME.p(), detail, None));
            }
            Err(e) => {
                out.push(item(Level::Warn, t::UPNP_NAME.p(), t::UPNP_ERR.arg("gw", gw).arg("err", e), Some(t::UPNP_FIX.p())));
            }
        }
    }
}

/// Port scan of the gateway admin ports (the `router-audit` feature).
#[cfg(feature = "router-audit")]
async fn gateway_ports(gw: Ipv4Addr, out: &mut Vec<Line>) {
    let ports = lw_router::audit::probe_gateway_ports(gw).await;
    let high: Vec<String> = ports.iter().filter(|p| p.open && p.risk == "high").map(|p| format!("{} ({})", p.port, p.service)).collect();
    let open_list: Vec<String> = ports.iter().filter(|p| p.open).map(|p| format!("{}/{}", p.port, p.service)).collect();
    if !high.is_empty() {
        let detail = t::PORTS_INSECURE.arg("gw", gw).arg("list", high.join(", "));
        out.push(item(Level::Warn, t::PORTS_NAME.p(), detail, Some(t::PORTS_INSECURE_FIX.p())));
    } else {
        let detail =
            if open_list.is_empty() { t::PORTS_NONE.arg("gw", gw) } else { t::PORTS_OPEN.arg("gw", gw).arg("list", open_list.join(", ")) };
        out.push(item(Level::Ok, t::PORTS_NAME.p(), detail, None));
    }
}

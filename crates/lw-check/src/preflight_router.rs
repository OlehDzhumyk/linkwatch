//! Router checks of `check`: optional gateway admin ports and UPnP IGD reachability.

use crate::{Item, Level, item};
use lw_config::Config;
use std::net::Ipv4Addr;

/// Optional router LAN ports + UPnP IGD reachability.
pub(crate) async fn router_checks(cfg: &Config, gw: Ipv4Addr, out: &mut Vec<Item>) {
    #[cfg(feature = "router-audit")]
    gateway_ports(gw, out).await;
    #[cfg(not(feature = "router-audit"))]
    out.push(item(Level::Ok, "gateway ports", "skipped: this build has no `router-audit` feature", None));
    if cfg.router.enabled && cfg.router.upnp {
        match lw_router::probe_upnp_meta(gw, cfg.router.upnp_url.as_deref()).await {
            Ok(m) => out.push(item(
                Level::Ok,
                "router UPnP",
                format!(
                    "{} {} ({})",
                    m.vendor.as_deref().unwrap_or("IGD"),
                    m.model.as_deref().unwrap_or("router"),
                    m.wan_status.as_deref().unwrap_or("ok")
                ),
                None,
            )),
            Err(e) => out.push(item(
                Level::Warn,
                "router UPnP",
                format!("{gw}: {e}"),
                Some("enable UPnP IGD on the router or set explicit [router] upnp_url"),
            )),
        }
    }
}

/// Port scan of the gateway admin ports (the `router-audit` feature).
#[cfg(feature = "router-audit")]
async fn gateway_ports(gw: Ipv4Addr, out: &mut Vec<Item>) {
    let ports = lw_router::audit::probe_gateway_ports(gw).await;
    let high: Vec<String> = ports.iter().filter(|p| p.open && p.risk == "high").map(|p| format!("{} ({})", p.port, p.service)).collect();
    let open_list: Vec<String> = ports.iter().filter(|p| p.open).map(|p| format!("{}/{}", p.port, p.service)).collect();
    if !high.is_empty() {
        out.push(item(
            Level::Warn,
            "gateway ports",
            format!("{gw} insecure open: {}", high.join(", ")),
            Some("disable Telnet/FTP in router administration settings"),
        ));
    } else {
        out.push(item(
            Level::Ok,
            "gateway ports",
            if open_list.is_empty() { format!("{gw}: no tested admin ports open") } else { format!("{gw} open: {}", open_list.join(", ")) },
            None,
        ));
    }
}

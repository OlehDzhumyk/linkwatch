//! `linkwatch check`: preflight before a multi-night run. Prints one line per check
//! and an explanation how to fix each problem. Exit code 1 when any check fails.
//!
//! The root of the crate `lw-check` (ADR 0007): a service above `lw-run`.

mod calibrate;
#[cfg(test)]
mod dead_path_tests;
mod deep;
mod host;
pub mod limits;
mod net;
mod preflight_local;
mod preflight_net;
mod preflight_router;
mod preflight_target;
mod preflight_wifi;
pub mod readiness;
mod retention;
mod start;
pub mod web_access;
mod web_guests;
mod web_token;

pub use calibrate::{calibrate, calibration_items};
pub use deep::deep;
pub use start::{check_at_start, path_may_come_up};

use lw_config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    /// A fact with nothing to repair.
    Info,
    Warn,
    Fail,
}

pub struct Item {
    /// Stable readiness code (docs/ADVISOR.md); empty when the item has no readiness meaning.
    pub code: &'static str,
    pub level: Level,
    pub name: String,
    pub detail: String,
    pub fix: Option<String>,
}

pub(crate) fn item(level: Level, name: impl Into<String>, detail: impl Into<String>, fix: Option<&str>) -> Item {
    Item { code: "", level, name: name.into(), detail: detail.into(), fix: fix.map(String::from) }
}

impl Item {
    /// Sets the readiness code.
    pub(crate) fn code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }
}

fn read_trim(p: &str) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

pub async fn check(cfg: &Config) -> Vec<Item> {
    let mut out = Vec::new();
    let ifaces = net::ifaces(cfg);
    if ifaces.is_empty() {
        let fix = "plug in a cable or a network adapter, or join a Wi-Fi network at OS level (`sudo nmcli device wifi connect \"<network>\" --ask`): in auto mode the service adds it when it appears, with no restart";
        let line = item(Level::Fail, "interfaces", "no network interface to monitor yet", Some(fix));
        out.push(line.code("no_live_path"));
        return out;
    }
    preflight_net::icmp_permission(&mut out);
    let scan = preflight_net::interfaces(cfg, &ifaces, &mut out).await;
    let same = preflight_net::arp_same_subnet(&scan.subnets, &mut out);
    let wifi_on_24ghz = preflight_wifi::wifi_checks(&ifaces, &mut out);
    // After the interface pings, so that the ARP table has the gateway MACs.
    preflight_target::checks(cfg, &ifaces, &mut out);

    // Host settings and background programs that can imitate network faults.
    out.extend(host::checks(
        std::path::Path::new("/"),
        &ifaces,
        &host::Ctx { wifi_on_24ghz, shared_subnet: same, dns_servers_configured: !cfg.targets.dns_servers.is_empty() },
    ));
    out.push(preflight_local::data_dir(cfg));
    out.push(preflight_local::clock());
    out.push(retention::item_of(cfg));
    preflight_local::wired_path(&ifaces, &mut out);
    let path = std::path::Path::new(lw_config::credentials::CREDENTIALS_PATH);
    let file = lw_config::credentials::read(path);
    out.extend(web_token::token_file(cfg, &file, path));
    let guests = lw_config::guests::read(&lw_config::guests::path(&cfg.data_dir));
    out.extend(web_guests::guests_file(cfg, &guests));
    out.extend(preflight_local::web_port(cfg, cfg.web.resolve(&file).listen));
    out.push(evidence_level::item_now(cfg)); // task 0431
    if let Some(gw) = scan.first_gw {
        preflight_router::router_checks(cfg, gw, &mut out).await;
    }
    out
}

pub fn print(items: &[Item]) -> bool {
    let mut ok = true;
    for i in items {
        let tag = match i.level {
            Level::Ok => "  ok ",
            Level::Info => "info ",
            Level::Warn => "WARN ",
            Level::Fail => "FAIL ",
        };
        println!("{tag} {:<22} {}", i.name, i.detail);
        if let (Some(f), true) = (&i.fix, i.level != Level::Ok) {
            println!("      {:<22} fix: {f}", "");
        }
        ok &= i.level != Level::Fail;
    }
    ok
}

// Task 0434.
#[cfg(test)]
mod wifi_join_tests;
// Task 0431.
mod evidence_level;

#[cfg(test)]
mod lang_tests;

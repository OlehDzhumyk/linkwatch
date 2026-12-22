//! `linkwatch check`: preflight before a multi-night run. Prints one line per check
//! and an explanation how to fix each problem. Exit code 1 when any check fails. The words are in
//! English or Ukrainian (`text`, task 0479).
//!
//! The root of the crate `lw-check` (ADR 0007): a service above `lw-run`.

mod alerts;
mod calibrate;
#[cfg(test)]
mod dead_path_tests;
mod deep;
mod host;
pub mod limits;
mod line;
mod net;
mod preflight_local;
mod preflight_net;
mod preflight_router;
mod preflight_target;
mod preflight_wifi;
pub mod readiness;
mod retention;
pub mod service_socket;
mod start;
mod text;
pub mod web_access;
mod web_guests;
mod web_home;
mod web_token;

pub use calibrate::{calibrate, calibration_items};
pub use deep::deep;
pub use line::Line;
pub use start::{check_at_start, path_may_come_up};
pub use text::Lang;
pub use web_home::Fingerprint;

pub(crate) use line::item;
use lw_config::Config;
use text::net as t;
use text::report::PRINT_FIX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    /// A fact with nothing to repair.
    Info,
    Warn,
    Fail,
}

#[derive(Debug, Clone)]
pub struct Item {
    /// Stable readiness code (docs/ADVISOR.md); empty when the item has no readiness meaning.
    pub code: &'static str,
    pub level: Level,
    pub name: String,
    pub detail: String,
    pub fix: Option<String>,
}

/// A line of a test with its words as given (they are the same in each language).
#[cfg(test)]
pub(crate) fn plain(level: Level, name: impl Into<String>, detail: impl Into<String>, fix: Option<&str>) -> Line {
    use text::report::VALUE;
    item(level, VALUE.arg("v", name.into()), VALUE.arg("v", detail.into()), fix.map(|f| VALUE.arg("v", f)))
}

fn read_trim(p: &str) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// The items of `check` in English, for the start check and the web.
pub async fn check(cfg: &Config, fingerprint: Fingerprint) -> Vec<Item> {
    line::items(check_lines(cfg, fingerprint).await)
}

/// The lines of `check`, which print in each language.
pub async fn check_lines(cfg: &Config, fingerprint: Fingerprint) -> Vec<Line> {
    let mut out = Vec::new();
    let found = net::ifaces(cfg);
    unmeasured_lines(found.as_ref(), &mut out);
    let ifaces = found.unwrap_or_default().paths;
    if ifaces.is_empty() {
        // All problems of the host at once: the person must not find the next one at each run.
        preflight_net::icmp_permission(&mut out);
        host_lines(cfg, &ifaces, host::Ctx::default(), fingerprint, &mut out);
        return out;
    }
    preflight_net::icmp_permission(&mut out);
    let scan = preflight_net::interfaces(cfg, &ifaces, &mut out).await;
    let same = preflight_net::arp_same_subnet(&scan.subnets, &mut out);
    let wifi_on_24ghz = preflight_wifi::wifi_checks(&ifaces, &mut out);
    // After the interface pings, so that the ARP table has the gateway MACs.
    preflight_target::checks(cfg, &ifaces, &mut out);

    host_lines(cfg, &ifaces, host::Ctx { wifi_on_24ghz, shared_subnet: same, ..Default::default() }, fingerprint, &mut out);
    if let Some(gw) = scan.first_gw {
        preflight_router::router_checks(cfg, gw, &mut out).await;
    }
    out
}

/// The lines of what is not measured: no interface, interfaces that were not read (`None`), and each
/// one without a role (task 0627).
fn unmeasured_lines(found: Option<&lw_sense::link::Candidates>, out: &mut Vec<Line>) {
    let none = match found {
        None => Some((&t::IFACES_UNREAD, &t::IFACES_UNREAD_FIX)),
        Some(c) if c.paths.is_empty() => Some((&t::IFACES_NONE, &t::IFACES_FIX)),
        Some(_) => None,
    };
    if let Some((detail, fix)) = none {
        out.push(item(Level::Fail, t::IFACES_NAME.p(), detail.p(), Some(fix.p())).code("no_live_path"));
    }
    for iface in found.iter().flat_map(|c| &c.no_role) {
        let fix = t::IFACE_NO_ROLE_FIX.arg("iface", iface);
        out.push(item(Level::Warn, t::IFACE_NO_ROLE_NAME.arg("iface", iface), t::IFACE_NO_ROLE.p(), Some(fix)));
    }
}

/// The lines of the host itself: they need no path. Without an interface, the "wired path" line
/// would repeat the "interfaces" line, so it stays out.
fn host_lines(cfg: &Config, ifaces: &[(String, lw_model::IfaceRole)], ctx: host::Ctx, fingerprint: Fingerprint, out: &mut Vec<Line>) {
    // Host settings and background programs that can imitate network faults.
    let ctx = host::Ctx { dns_servers_configured: !cfg.targets.dns_servers.is_empty(), ..ctx };
    out.extend(host::checks(std::path::Path::new("/"), ifaces, &ctx));
    out.push(preflight_local::data_dir(cfg));
    out.push(preflight_local::clock());
    out.push(retention::item_of(cfg));
    out.push(alerts::item_of(cfg)); // task 0520
    if !ifaces.is_empty() {
        preflight_local::wired_path(ifaces, out);
    }
    let path = std::path::Path::new(lw_config::credentials::CREDENTIALS_PATH);
    let file = lw_config::credentials::read(path);
    out.extend(web_token::token_file(cfg, &file, path));
    let guests = lw_config::guests::read(&lw_config::guests::path(&cfg.data_dir));
    out.extend(web_guests::guests_file(cfg, &guests));
    let home = lw_config::home::read(&lw_config::home::path(&cfg.data_dir));
    out.extend(web_home::home_file(cfg, &file, &home, fingerprint));
    out.extend(preflight_local::web_port(cfg, cfg.web.resolve(&file).listen));
    out.push(evidence_level::item_now(cfg)); // task 0431
    out.extend(readiness::escalate::line_now(cfg)); // task 0432: after incidents
}

/// Prints English items (`linkwatch calibrate`). False when one failed.
pub fn print(items: &[Item]) -> bool {
    print!("{}", render(items, Lang::En));
    items.iter().all(|i| i.level != Level::Fail)
}

/// Prints the lines of `check` and the readiness block in `lang`. False when one line failed.
pub fn print_check(lines: &[Line], cfg: &Config, lang: Lang) -> bool {
    let items: Vec<Item> = lines.iter().map(|l| l.localized(lang)).collect();
    print!("{}", render(&items, lang));
    print!("{}", readiness::render(&readiness::assess_in(&items, cfg, lang), lang));
    items.iter().all(|i| i.level != Level::Fail)
}

/// The text of the items: one line each, and a fix line under each item that is not `ok`. The
/// level tags stay as they are in each language.
pub(crate) fn render(items: &[Item], lang: Lang) -> String {
    let mut out = String::new();
    for i in items {
        let tag = match i.level {
            Level::Ok => "  ok ",
            Level::Info => "info ",
            Level::Warn => "WARN ",
            Level::Fail => "FAIL ",
        };
        out.push_str(&format!("{tag} {:<22} {}\n", i.name, i.detail));
        if let (Some(f), true) = (&i.fix, i.level != Level::Ok) {
            out.push_str(&format!("      {:<22} {}\n", "", PRINT_FIX.arg("fix", f).render(lang)));
        }
    }
    out
}

// Task 0434.
#[cfg(test)]
mod wifi_join_tests;
// Task 0431.
mod evidence_level;
// Task 0479.
#[cfg(test)]
mod lang_tests;

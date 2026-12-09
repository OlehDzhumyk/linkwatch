//! The check item `target network` (task 0442, docs/design/target-network.md §6): the network of each
//! path, what the next start does with the newest session, and a VPN. The read is the one of the run
//! (`lw_run::read_targets`) and the rules are `same_target` and the start rule (`lw_run::next_start`);
//! this file only writes lines.

use super::{Item, Level, item};
use lw_config::Config;
use lw_model::{IfaceRole, PathTarget, RunCounters, TargetMatch, TargetStep};
use lw_run::{NextStart, next_start, read_targets, same_target};
use lw_sense::sentinels::{Sentinels, tunnels_up};
use std::path::Path;

pub(crate) fn checks(cfg: &Config, ifaces: &[(String, IfaceRole)], out: &mut Vec<Item>) {
    let vpn = vpn_route(Path::new("/"), ifaces, |left_out| Sentinels::new("/", left_out));
    out.extend(items(cfg, &read_targets(ifaces, cfg), vpn.as_deref()));
}

/// The lines for the paths as read `now`. `vpn` is the tunnel that has the default route.
fn items(cfg: &Config, now: &[PathTarget], vpn: Option<&str>) -> Vec<Item> {
    let mut out: Vec<Item> = now.iter().map(path_item).collect();
    // A service that measures has its session already: a line about "the next start" would be
    // read as being about this one, and the newest session is the one that is being written.
    if !crate::start::in_service() {
        out.push(start_item(cfg, next_start(cfg, now)));
    }
    out.extend(split_items(now));
    out.extend(vpn.map(vpn_item));
    out
}

fn line(level: Level, detail: String, fix: Option<&str>) -> Item {
    item(level, "target network", detail, fix).code("target_network")
}

/// One path: its Wi-Fi name, gateway, whether the gateway MAC is known, and its subnet.
fn path_item(t: &PathTarget) -> Item {
    let Some(gateway) = t.gateway_ip else {
        let why = "no link, no IPv4 address or no default route";
        return line(Level::Info, format!("{}: no gateway at this moment ({why}): not compared", t.iface), None);
    };
    let wifi = t.ssid.as_ref().map_or_else(String::new, |s| format!("Wi-Fi {s:?}, "));
    let subnet = t.subnet.as_ref().map_or_else(String::new, |s| format!(", subnet {s}"));
    // The rule says what a usable MAC is: against itself, a path with one decides at the MAC step.
    let known = same_target(t, t) == TargetMatch::Same(TargetStep::GatewayMac);
    let (level, mac) = if known { (Level::Ok, "MAC known") } else { (Level::Info, "gateway MAC not yet known") };
    line(level, format!("{}: {wifi}gateway {gateway}, {mac}{subnet}", t.iface), None)
}

/// `check` takes no start option, so each line about the next start says which start it is about.
const ASSUMES: &str = "this assumes a start with no --point, --label or --new-session";

fn start_item(cfg: &Config, next: NextStart) -> Item {
    let ok = |detail: String| line(Level::Ok, detail, None);
    match next {
        NextStart::First => ok("no session yet: the first start opens one".into()),
        NextStart::Unreadable(why) => {
            let dir = cfg.data_dir.display();
            line(
                Level::Info,
                format!("cannot read {dir} ({why}): run the check as the service user (`sudo -u linkwatch linkwatch check`)"),
                None,
            )
        }
        NextStart::Continues { id, compared } => {
            let network = if compared { "same network" } else { "no path to compare" };
            ok(format!("the next start continues session {id} ({network}); {ASSUMES}"))
        }
        NextStart::NewSession { previous } => ok(format!(
            "the next start opens a new session (it does not continue session {previous}: more than 12 h old, \
             or another point, label, note or measurement setting); {ASSUMES}"
        )),
        NextStart::OtherNetwork { previous, iface, step } => {
            let what = match step {
                TargetStep::Ssid => "SSID",
                TargetStep::GatewayMac => "gateway MAC",
                TargetStep::GatewayIpSubnet => "gateway IP or subnet",
            };
            let detail = format!(
                "the next start opens a new session: {iface} is on another network than session {previous} ({what} differs); {ASSUMES}"
            );
            line(Level::Warn, detail, Some("if this run belongs to that session, join its network before the start"))
        }
    }
}

/// Every pair of paths that is not on one network, by the same rule.
fn split_items(now: &[PathTarget]) -> Vec<Item> {
    let mut out = Vec::new();
    for (i, a) in now.iter().enumerate() {
        for b in &now[i + 1..] {
            let TargetMatch::Different(step) = same_target(a, b) else { continue };
            let how = if step == TargetStep::Ssid { "are on different Wi-Fi networks" } else { "reach different gateways" };
            let detail = format!("{} and {} {how}: the paths do not measure one network", a.iface, b.iface);
            out.push(line(Level::Warn, detail, Some("connect all paths to the same router and network")));
        }
    }
    out
}

fn vpn_item(tunnel: &str) -> Item {
    let detail = format!("the default route of the host goes through {tunnel} (VPN): probes stay on each path");
    line(Level::Warn, detail, Some("switch the VPN off for a clean night"))
}

/// The tunnel that carries the route of the host to the internet. It asks the VPN sentinel of the run
/// (`vpn_active`), with every other tunnel left out, so the answer is about one tunnel. `root` is
/// the file system of the host, and `sentinel` makes a sentinel that leaves out the given
/// interfaces (a test gives its own tree and routes).
fn vpn_route(root: &Path, ifaces: &[(String, IfaceRole)], sentinel: impl Fn(Vec<String>) -> Sentinels) -> Option<String> {
    let monitored: Vec<String> = ifaces.iter().map(|(n, _)| n.clone()).collect();
    let tunnels = tunnels_up(&root.join("sys/class/net"), &monitored)?;
    tunnels
        .iter()
        .find(|one| {
            let others = tunnels.iter().filter(|t| t != one);
            let left_out = monitored.iter().chain(others).cloned().collect();
            let mut read = RunCounters::default();
            sentinel(left_out).add(0, &mut read);
            read.host.vpn_active == Some(true)
        })
        .cloned()
}

#[cfg(test)]
mod fs_b11_tests;
#[cfg(test)]
mod tests;

//! The check item `target network` (task 0442, docs/design/target-network.md §6): the network of each
//! path, what the next start does with the newest session, and a VPN. The read is the one of the run
//! (`lw_run::read_targets`) and the rules are `same_target` and the start rule (`lw_run::next_start`);
//! this file only writes lines; the words are in `text/net.rs`.

use super::{Level, Line, item};
use crate::text::net as t;
use crate::text::{Phrase, report::VALUE};
use lw_config::Config;
use lw_model::{IfaceRole, PathTarget, RunCounters, TargetMatch, TargetStep};
use lw_run::{NextStart, next_start, read_targets, same_target};
use lw_sense::sentinels::{Sentinels, tunnels_up};
use std::path::Path;

pub(crate) fn checks(cfg: &Config, ifaces: &[(String, IfaceRole)], out: &mut Vec<Line>) {
    let vpn = vpn_route(Path::new("/"), ifaces, |left_out| Sentinels::new("/", left_out));
    out.extend(items(cfg, &read_targets(ifaces, cfg), vpn.as_deref()));
}

/// The lines for the paths as read `now`. `vpn` is the tunnel that has the default route.
fn items(cfg: &Config, now: &[PathTarget], vpn: Option<&str>) -> Vec<Line> {
    let mut out: Vec<Line> = now.iter().map(path_item).collect();
    // A service that measures has its session already: a line about "the next start" would be
    // read as being about this one, and the newest session is the one that is being written.
    if !crate::start::in_service() {
        out.push(start_item(cfg, next_start(cfg, now)));
    }
    out.extend(split_items(now));
    out.extend(vpn.map(vpn_item));
    out
}

fn line(level: Level, detail: Phrase, fix: Option<Phrase>) -> Line {
    item(level, t::TARGET_NAME.p(), detail, fix).code("target_network")
}

/// One path: its Wi-Fi name, gateway, whether the gateway MAC is known, and its subnet.
fn path_item(p: &PathTarget) -> Line {
    let Some(gateway) = p.gateway_ip else {
        return line(Level::Info, t::TARGET_NO_GATEWAY.arg("iface", &p.iface), None);
    };
    let wifi = p.ssid.as_ref().map_or_else(|| VALUE.arg("v", ""), |s| t::TARGET_WIFI.arg("ssid", format!("{s:?}")));
    let subnet = p.subnet.as_ref().map_or_else(|| VALUE.arg("v", ""), |s| t::TARGET_SUBNET.arg("subnet", s));
    // The rule says what a usable MAC is: against itself, a path with one decides at the MAC step.
    let known = same_target(p, p) == TargetMatch::Same(TargetStep::GatewayMac);
    let (level, mac) = if known { (Level::Ok, &t::TARGET_MAC_KNOWN) } else { (Level::Info, &t::TARGET_MAC_UNKNOWN) };
    let detail = t::TARGET_PATH.arg("iface", &p.iface).sub("wifi", wifi).arg("gw", gateway).sub("mac", mac.p()).sub("subnet", subnet);
    line(level, detail, None)
}

/// `check` takes no start option, so each line about the next start says which start it is about
/// (`TARGET_ASSUMES`).
fn start_item(cfg: &Config, next: NextStart) -> Line {
    let ok = |detail: Phrase| line(Level::Ok, detail.sub("assumes", t::TARGET_ASSUMES.p()), None);
    match next {
        NextStart::First => line(Level::Ok, t::TARGET_FIRST.p(), None),
        NextStart::Unreadable(why) => line(Level::Info, t::TARGET_UNREADABLE.arg("dir", cfg.data_dir.display()).arg("why", why), None),
        NextStart::Continues { id, compared } => {
            let network = if compared { &t::TARGET_SAME_NETWORK } else { &t::TARGET_NO_COMPARE };
            ok(t::TARGET_CONTINUES.arg("id", id).sub("network", network.p()))
        }
        NextStart::NewSession { previous } => ok(t::TARGET_NEW.arg("previous", previous)),
        NextStart::OtherNetwork { previous, iface, step } => {
            let what = match step {
                TargetStep::Ssid => &t::TARGET_STEP_SSID,
                TargetStep::GatewayMac => &t::TARGET_STEP_MAC,
                TargetStep::GatewayIpSubnet => &t::TARGET_STEP_IP,
            };
            let detail = t::TARGET_OTHER.arg("iface", iface).arg("previous", previous).sub("what", what.p());
            line(Level::Warn, detail.sub("assumes", t::TARGET_ASSUMES.p()), Some(t::TARGET_OTHER_FIX.p()))
        }
    }
}

/// Every pair of paths that is not on one network, by the same rule.
fn split_items(now: &[PathTarget]) -> Vec<Line> {
    let mut out = Vec::new();
    for (i, a) in now.iter().enumerate() {
        for b in &now[i + 1..] {
            let TargetMatch::Different(step) = same_target(a, b) else { continue };
            let how = if step == TargetStep::Ssid { &t::TARGET_SPLIT_SSID } else { &t::TARGET_SPLIT_GATEWAY };
            let detail = t::TARGET_SPLIT.arg("a", &a.iface).arg("b", &b.iface).sub("how", how.p());
            out.push(line(Level::Warn, detail, Some(t::TARGET_SPLIT_FIX.p())));
        }
    }
    out
}

fn vpn_item(tunnel: &str) -> Line {
    line(Level::Warn, t::TARGET_VPN.arg("tunnel", tunnel), Some(t::TARGET_VPN_FIX.p()))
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

//! Which session a start continues or opens, and the network fingerprint it starts with.

use crate::config::Config;
use crate::control::SessionRequest;
use crate::model::*;
use crate::{link, store, wifi};
use lw_core::target_network::{fill, first_difference};
use std::path::Path;

/// A stopped session is continued when the monitor restarts within this time
/// (reboot, package upgrade, crash) with the same point, label, note and configuration.
const CONTINUE_WITHIN_S: i64 = 12 * 3600;

/// Configuration parts that change what a sample means: which paths are probed, against what,
/// how often, and how a tick becomes a state. Everything else (speed tests, web, alerts,
/// advisor, router telemetry, new sections with defaults after an upgrade) may change without
/// splitting a night into two sessions.
const MEASUREMENT_KEYS: [&str; 7] =
    ["/interfaces", "/targets", "/intervals/probe_ms", "/intervals/probe_timeout_ms", "/intervals/dns_s", "/intervals/tcp_s", "/classify"];

/// True when two stored configurations measure the same way (see [`MEASUREMENT_KEYS`]). Both are
/// compared with the defaults of this package filled in (task 0465, E5): a key that a new package
/// writes with its default into a measurement section (as `targets.ipv6`) is no change.
pub(crate) fn same_measurement(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    let (a, b) = (with_defaults(a), with_defaults(b));
    MEASUREMENT_KEYS.iter().all(|k| a.pointer(k) == b.pointer(k))
}

/// The measurement sections of a stored configuration, read as this package reads a config file
/// (a missing key takes its default) and written again. A configuration that this package cannot
/// read (a key it does not know) stays as it is.
fn with_defaults(stored: &serde_json::Value) -> serde_json::Value {
    let Some(all) = stored.as_object() else { return stored.clone() };
    let measured = |k: &str| MEASUREMENT_KEYS.iter().any(|m| m.split('/').nth(1) == Some(k));
    let sections = all.iter().filter(|(k, _)| measured(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    serde_json::from_value::<Config>(serde_json::Value::Object(sections)).map(|c| crate::config_json(&c)).unwrap_or_else(|_| stored.clone())
}

/// Top-level configuration sections that differ (for the note in a continued session).
pub(crate) fn changed_sections(old: &serde_json::Value, new: &serde_json::Value) -> Vec<String> {
    let (Some(o), Some(n)) = (old.as_object(), new.as_object()) else { return Vec::new() };
    let mut keys: Vec<String> = o.keys().chain(n.keys()).filter(|k| o.get(*k) != n.get(*k)).cloned().collect();
    keys.sort();
    keys.dedup();
    keys
}

/// What a start chose: the session id, its start time when it continues, the configuration sections
/// that changed in a continued session, the note when the network alone opened a new session, and
/// the targets the session measures.
#[derive(Debug)]
pub(crate) struct Choice {
    pub id: String,
    pub started: Option<chrono::DateTime<chrono::Utc>>,
    pub config_changes: Vec<String>,
    pub network_note: Option<String>,
    pub targets: Vec<PathTarget>,
}

/// Reuse the newest session with the same point/label/note and the same measurement settings
/// when its last heartbeat is recent (restart after crash, reboot or upgrade), otherwise create
/// a new one. `targets` is the network of each path now.
pub(crate) fn choose_session(
    data_dir: &Path,
    params: &SessionRequest,
    new_session: bool,
    config: &serde_json::Value,
    targets: &[PathTarget],
) -> Choice {
    let now = chrono::Utc::now();
    let mut sessions = store::read::sessions(data_dir);
    sessions.sort_by_key(|s| std::cmp::Reverse(s.1.started));
    let mut opened_for_network = None;
    if !new_session && let Some((dir, meta)) = sessions.first() {
        let recent = store::read::last_heartbeat(dir).is_some_and(|t| (now - t).num_seconds() < CONTINUE_WITHIN_S);
        let unfinished = !dir.join("summary.json").exists();
        if (unfinished || recent)
            && meta.point == params.point
            && meta.label == params.label
            && meta.note == params.note
            && same_measurement(&meta.config, config)
        {
            // Design §4 step 3: no path on a different network. A meta without targets (before
            // task 0442) has no path to compare, so it continues as before.
            let Some((iface, step)) = first_difference(&meta.targets, targets) else {
                return Choice {
                    id: meta.session.clone(),
                    started: Some(meta.started),
                    config_changes: changed_sections(&meta.config, config),
                    network_note: None,
                    targets: continued_targets(&meta.targets, targets),
                };
            };
            opened_for_network = Some(network_note(&meta.session, iface, step));
        }
    }
    let mut id = now.format("%Y%m%dT%H%M%SZ").to_string();
    if let Some(p) = &params.point {
        let slug: String = p.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
        id.push('_');
        id.push_str(&slug);
    }
    // Never reuse the directory of an existing session by accident (two starts in one second).
    let base = id.clone();
    let mut n = 1;
    while data_dir.join(&id).exists() {
        n += 1;
        id = format!("{base}-{n}");
    }
    Choice { id, started: None, config_changes: Vec::new(), network_note: opened_for_network, targets: targets.to_vec() }
}

/// The note of a new session that the network alone opened: the session before, the path and the
/// rule step. The start rule and the split during a run write the same text.
pub(crate) fn network_note(previous: &str, iface: &str, step: TargetStep) -> String {
    let step = match step {
        TargetStep::Ssid => "SSID",
        TargetStep::GatewayMac => "gateway MAC",
        TargetStep::GatewayIpSubnet => "gateway IP and subnet",
    };
    format!("network differs from session {previous}: path {iface}, {step}")
}

/// The targets of a continued session: the stored target of each path, its empty fields filled from
/// now (a fill is not a change); a path with no stored target takes the one of now.
fn continued_targets(stored: &[PathTarget], now: &[PathTarget]) -> Vec<PathTarget> {
    now.iter()
        .map(|n| {
            let mut t = stored.iter().find(|s| s.iface == n.iface).cloned().unwrap_or_else(|| n.clone());
            fill(&mut t, n);
            t
        })
        .collect()
}

/// The network seen at session start: gateway, subnet and the BSSIDs of associated Wi-Fi paths.
pub(crate) fn initial_fingerprint(ifaces: &[(String, IfaceRole)], cfg: &Config) -> Option<NetworkFingerprint> {
    let mut fp = NetworkFingerprint { isp_hop: cfg.targets.isp_hop.and_then(as_v4), ..Default::default() };
    let mut ordered: Vec<&(String, IfaceRole)> = ifaces.iter().collect();
    ordered.sort_by_key(|(_, r)| if *r == IfaceRole::Wifi { 1 } else { 0 });
    for (name, _) in ordered {
        let l = link::read(name);
        if l.carrier && l.ipv4.is_some() {
            let gw = cfg.targets.gateway.and_then(as_v4).or(l.gateway);
            if fp.gateway_ip.is_none() {
                fp.gateway_ip = gw;
            }
            if fp.gateway_mac.is_none() {
                fp.gateway_mac = gw.and_then(|g| link::arp_mac(g, Some(name)).or_else(|| link::arp_mac(g, None)));
            }
            if fp.subnet.is_none() {
                fp.subnet = l.ipv4.zip(l.prefix_len).map(|(ip, p)| subnet_cidr(ip.into(), p));
            }
        }
    }
    if let Ok(mut nl) = wifi::Nl80211::open() {
        for (name, role) in ifaces {
            if *role == IfaceRole::Wifi
                && let Ok(st) = nl.station(name)
                && st.connected
                && let Some(b) = st.bssid
                && !fp.bssids.contains(&b)
            {
                fp.bssids.push(b);
            }
        }
    }
    (fp != NetworkFingerprint::default()).then_some(fp)
}

#[cfg(test)]
mod tests;

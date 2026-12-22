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

/// A measurement key that a stored configuration may miss: a later package added it, and a
/// stored configuration without it measured as `equals` does (task 0480). Every other key is in each
/// stored configuration: `config_json` writes every field, and each measured struct denies unknown
/// fields. So a stored configuration without any other key, or with a key this package does not
/// know, measured another way: it opens a new session.
struct MayBeAbsent {
    /// JSON pointer, inside one of [`MEASUREMENT_KEYS`].
    pointer: &'static str,
    /// The release after which a package writes the key.
    #[cfg_attr(not(test), expect(dead_code, reason = "a record for people; the list test reads it"))]
    since: &'static str,
    /// The value (JSON text) that a stored configuration without the key equals.
    equals: &'static str,
}

/// The keys added to a measurement section since v0.11.0. A new key in such a section either
/// gets a row here, with the value its absence equals, or its task names the new session.
const MAY_BE_ABSENT: [MayBeAbsent; 2] = [
    // A package before task 0462 sent no IPv6 probe: a stored configuration without the key
    // measured as `off`. So a session stored before IPv6 probing does not continue under `auto`
    // (task 0462 reject 2, review 0480 r1 f1). The keys `/targets/internet6` and `/targets/tcp6`
    // (task 0462) are not in this list: a stored configuration without them opens a new session.
    // Every real stored configuration without `ipv6` (0.13) also has no `internet6` and `tcp6`,
    // so a session stored before task 0462 also ends under `ipv6 = "off"`. This row changes a
    // result only for a synthetic configuration (review 0462 r1 f5).
    MayBeAbsent { pointer: "/targets/ipv6", since: "after 0.13.0 (task 0228)", equals: "\"off\"" },
    // A package before task 0225 asked no STUN server: the empty list, which is also the default.
    MayBeAbsent { pointer: "/targets/stun", since: "after 1.0.0 (task 0225)", equals: "[]" },
];

/// True when the session with the `stored` configuration may continue under the configuration of
/// `now`: each of [`MEASUREMENT_KEYS`] is equal. A key of [`MAY_BE_ABSENT`] that `stored` misses
/// takes the value its absence equals; no other key is filled in (task 0480, E5).
pub(crate) fn same_measurement(stored: &serde_json::Value, now: &serde_json::Value) -> bool {
    let stored = with_absent_keys(stored);
    MEASUREMENT_KEYS.iter().all(|k| stored.pointer(k) == now.pointer(k))
}

/// `stored` with each missing key of [`MAY_BE_ABSENT`] set, when its section is there.
fn with_absent_keys(stored: &serde_json::Value) -> serde_json::Value {
    let mut out = stored.clone();
    for key in &MAY_BE_ABSENT {
        let Some((section, name)) = key.pointer.rsplit_once('/') else { continue };
        if let Some(obj) = out.pointer_mut(section).and_then(serde_json::Value::as_object_mut)
            && !obj.contains_key(name)
            && let Ok(v) = serde_json::from_str(key.equals)
        {
            obj.insert(name.to_string(), v);
        }
    }
    out
}

/// Top-level configuration sections that differ (for the note in a continued session). A key of
/// [`MAY_BE_ABSENT`] that `old` misses takes the value its absence equals, as in
/// [`same_measurement`]: a later package that added it changed no section (review 0480 r1 f2).
pub(crate) fn changed_sections(old: &serde_json::Value, new: &serde_json::Value) -> Vec<String> {
    let old = with_absent_keys(old);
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
    let mut id = store::session_id::build(now, params.point.as_deref());
    // Never reuse the directory of an existing session by accident (two starts in one second).
    let base = id.clone();
    let mut n = 1;
    while data_dir.join(&id).exists() {
        n += 1;
        id = format!("{base}-{n}");
    }
    Choice { id, started: None, config_changes: Vec::new(), network_note: opened_for_network, targets: targets.to_vec() }
}

/// The start of [`network_note`]; [`journal_note`] reads it.
const NETWORK_NOTE: &str = "network differs from session ";

/// The note of a new session that the network alone opened: the session before, the path and the
/// rule step. The start rule and the split during a run write the same text. The stored note
/// keeps the full name; the journal line has [`journal_note`].
pub(crate) fn network_note(previous: &str, iface: &str, step: TargetStep) -> String {
    let step = match step {
        TargetStep::Ssid => "SSID",
        TargetStep::GatewayMac => "gateway MAC",
        TargetStep::GatewayIpSubnet => "gateway IP and subnet",
    };
    format!("{NETWORK_NOTE}{previous}: path {iface}, {step}")
}

/// `note` for the journal: a network note names the session before by its stamp only (the point
/// names a place; task 0552). Any other note comes back as it is.
pub(crate) fn journal_note(note: &str) -> std::borrow::Cow<'_, str> {
    match note.strip_prefix(NETWORK_NOTE).and_then(|rest| rest.split_once(": ")) {
        Some((previous, tail)) => format!("{NETWORK_NOTE}{}: {tail}", store::session_id::stamp_of(previous)).into(),
        None => note.into(),
    }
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
        // An unread link says nothing about the network.
        if let Some(l) = link::read_with(name, false)
            && l.carrier
            && l.ipv4.is_some()
        {
            let gw = cfg.targets.gateway.and_then(as_v4).or(l.gateway);
            if fp.gateway_ip.is_none() {
                fp.gateway_ip = gw;
            }
            if fp.gateway_mac.is_none() {
                let mac = gw.and_then(|g| link::arp_mac(g, Some(name)).or_else(|| link::arp_mac(g, None)));
                fill_mac(&mut fp.gateway_mac, mac.as_deref());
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

//! What a reader that is not the owner may see of a stored line (task 0483 f1, ADR 0017): a
//! `path_trace` event loses its hop addresses, and a `mark` event its note (task 0428, design
//! canary-mark-and-stats §1.2 rule 2). A sample or a `link_change` event loses the host's global
//! IPv6 address and the IPv6 gateway (task 0462: the address holds the home's delegated prefix).
//! A `dhcp_lease` event loses the addresses of its servers (task 0486: they name the ISP as the
//! trace hops do); the roles stay. A sample loses the DNS server address, a Wi-Fi station and a
//! scan their SSIDs and BSSIDs, a router sample its model, a roam, reconnect or Wi-Fi disconnect
//! event its BSSIDs, a `note` event its text, a `security` event its detail, and the network
//! fingerprint (a `network_info` event and `session.network` of `/api/status`) its gateway
//! address and MAC, BSSIDs and ISP hop (task 0486 r2 to r4, owner decision "strip now": they
//! name the home, the ISP or the router).
//! The owner keeps them (the ISP hop is shown to the owner already). Used by `/api/events`,
//! `/api/sessions/{id}/events`, the `/api/live` feed, `/api/status` and `/api/scan`.
//!
//! Task 0491: the routes that read whole sessions (report, export, summary, session list, support
//! pack, compare, evidence, router audit and advice) give a reader that is not the owner a copy
//! too. Two kinds of rule: a field rule per record type for a value with no fixed form (an owner
//! note, a router model, an SSID), and one form rule for free text ([`scrub_text`]): every IPv4
//! or IPv6 address, every MAC or BSSID and every SSID becomes `[hidden]`, also in a field
//! that is added later and in text of an older writer. The table of every route and field: the
//! report of task 0491.
//!
//! Every record type, event kind and response field is named below, with no `_` arm (tasks 0486,
//! 0491): a new kind or field does not compile until it is decided here.

use super::report_types::ReportResponse;
use super::sessions::SessionEntry;
use crate::Role;
use crate::analyze::Report;
use crate::live::LiveSnapshot;
use crate::model::{
    DhcpLeaseEvent, Envelope, EventKind, LeaseHost, Link6, LinkState, NetworkFingerprint, PathTarget, Record, RouterSample, Sample,
    ScanReport, SessionMeta, WifiStation,
};
use crate::session::SessionResult;
use crate::support_report::{Audience, RedactionLevel, SupportOpts};
use axum::response::IntoResponse;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// `env` as `role` may see it. No copy when nothing is taken away.
pub(crate) fn for_role(env: &Envelope, role: Role) -> Cow<'_, Envelope> {
    if role == Role::Owner {
        return Cow::Borrowed(env);
    }
    let mut out = env.clone();
    strip(&mut out.rec);
    if out == *env { Cow::Borrowed(env) } else { Cow::Owned(out) }
}

/// `v` as a reader that is not the owner may see it, with `strip` applied; `None`: as stored.
fn copy_for<T: Clone + PartialEq>(v: &T, role: Role, strip: fn(&mut T)) -> Option<T> {
    if role == Role::Owner {
        return None;
    }
    let mut out = v.clone();
    strip(&mut out);
    (out != *v).then_some(out)
}

/// The last sample of a path as a reader that is not the owner may see it; `None`: as stored.
pub(crate) fn sample_for(s: &Sample, role: Role) -> Option<Sample> {
    copy_for(s, role, strip_sample)
}

/// The copies of the live state that `/api/status` and `/api/scan` give to `role` in place of the
/// stored values, by path name. Empty for the owner and where nothing is taken away.
#[derive(Default)]
pub(crate) struct LiveCopies {
    pub last: BTreeMap<String, Sample>,
    pub wifi: BTreeMap<String, WifiStation>,
    pub scan: BTreeMap<String, ScanReport>,
    pub router: Option<RouterSample>,
    /// `session` of the status.
    pub meta: Option<SessionMeta>,
}

impl LiveCopies {
    pub(crate) fn of(snap: &LiveSnapshot, role: Role) -> Self {
        if role == Role::Owner {
            return Self::default();
        }
        Self {
            last: by_name(&snap.ifaces, |i| i.last.as_ref().and_then(|s| sample_for(s, role))),
            wifi: by_name(&snap.ifaces, |i| i.wifi.as_ref().and_then(|w| copy_for(w, role, drop_network_ids))),
            scan: by_name(&snap.last_scan, |r| copy_for(r, role, strip_scan)),
            router: snap.router.as_ref().and_then(|r| copy_for(r, role, |r| r.model = None)),
            meta: snap.session.as_ref().and_then(|m| copy_for(m, role, strip_meta)),
        }
    }
}

/// The values that `copy` gives, by the name of their path.
fn by_name<S, T>(m: &BTreeMap<String, S>, copy: impl Fn(&S) -> Option<T>) -> BTreeMap<String, T> {
    m.iter().filter_map(|(n, v)| copy(v).map(|c| (n.clone(), c))).collect()
}

/// Takes from `rec` every value that only the owner may see.
fn strip(rec: &mut Record) {
    match rec {
        Record::Sample(s) => strip_sample(s),
        Record::Event(ev) => strip_event(ev),
        Record::Wifi(w) => drop_network_ids(w),
        Record::Scan(r) => strip_scan(r),
        Record::Router(r) => r.model = None,
        // As stored: radio, speed, host and LAN counts hold no address, network name or model.
        Record::Survey { .. }
        | Record::ChannelLoad(_)
        | Record::Speed(_)
        | Record::Heartbeat { .. }
        | Record::Host(_)
        | Record::Lan(_)
        | Record::Counters(_)
        | Record::Unknown => {}
    }
}

/// The IPv6 addresses of the link and the address of the DNS server asked.
fn strip_sample(s: &mut Sample) {
    drop_v6_address(&mut s.link);
    if let Some(d) = s.dns.as_mut() {
        d.server = None;
    }
}

fn drop_network_ids(w: &mut WifiStation) {
    (w.ssid, w.bssid) = (None, None);
}

/// Every network of a scan loses its name and BSSID (the BSSID becomes empty: it is not optional).
fn strip_scan(r: &mut ScanReport) {
    for b in &mut r.bss {
        (b.ssid, b.bssid) = (None, String::new());
    }
}

fn strip_event(ev: &mut EventKind) {
    match ev {
        EventKind::PathTrace(t) => t.hops.iter_mut().for_each(|h| h.addr = None),
        EventKind::Mark(m) => m.note = None,
        EventKind::PublicAddr(p) => p.hash.clear(), // task 0225: a guest never compares public addresses
        EventKind::LinkChange { from, to, .. } => [from, to].into_iter().for_each(drop_v6_address),
        EventKind::DhcpLease(d) => drop_lease_addresses(d),
        EventKind::NetworkInfo { fingerprint } => drop_network_addresses(fingerprint),
        EventKind::Roam { from_bssid, to_bssid, .. } => (*from_bssid, *to_bssid) = (None, None),
        EventKind::Reconnect { bssid, .. } | EventKind::WifiDisconnect { bssid, .. } => *bssid = None,
        // Free text: a note can name the ISP hop ("isp hop <addr> (was <prev>)"). No UI reads it.
        EventKind::Note { text } => text.clear(),
        // Free text: the gateway, its MACs, the DHCP and DNS servers, our SSID, a BSSID. The
        // detector, the severity and the interface stay.
        EventKind::Security { detail, .. } => detail.clear(),
        EventKind::Manager(_) => {} // task 0426: codes and a path of the run only (no D-Bus path, SSID or MAC)
        // Free text of the kernel and of an error: it can hold an address or a MAC (task 0491). The
        // form rule takes those; the rest stays, so a guest still reads what failed.
        EventKind::HostAlert { detail: text, .. } | EventKind::TaskRestart { error: text, .. } => scrub_in_place(text),
        // As stored: a guest saw these before task 0486; they hold no address, network name or
        // model. `Unknown` holds no field.
        EventKind::Start { .. }
        | EventKind::Stop { .. }
        | EventKind::StateChange { .. }
        | EventKind::VerdictChange { .. }
        | EventKind::ChannelChange { .. }
        | EventKind::ClockJump { .. }
        | EventKind::SuspendGap { .. }
        | EventKind::DroppedRecords { .. }
        | EventKind::DiskPressure { .. }
        | EventKind::Rtnl(_)
        | EventKind::Uevent(_)
        | EventKind::NetworkChange(_)
        | EventKind::Retention(_)
        | EventKind::LogFact(_)
        | EventKind::Readiness { .. }
        | EventKind::EvidenceLevel(_)
        | EventKind::Pmtu(_)
        | EventKind::Unknown => {}
    }
}

fn scrub_in_place(text: &mut String) {
    if let Cow::Owned(t) = scrub_text(text) {
        *text = t;
    }
}

/// The meta of a session (task 0491): the owner note (free text: it may name a place or a person),
/// the addresses of the network and of each path, the SSID of a path. The config gets the form
/// rule. The point and label stay: the guest page and the site plan show them.
fn strip_meta(m: &mut SessionMeta) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let SessionMeta {
        v: _, session: _, started: _, host: _, version: _, point: _, label: _, note, config, host_id: _, tz_offset_s: _,
        clock_synced: _, network, targets
    } = m;
    *note = None;
    scrub_value(config);
    network.iter_mut().for_each(drop_network_addresses);
    for t in targets {
        let PathTarget { iface: _, role: _, gateway_ip, gateway_mac, subnet: _, ssid } = t;
        (*gateway_ip, *gateway_mac, *ssid) = (None, None, None);
    }
}

/// The gateway address and MAC, the BSSIDs and the ISP hop. The subnet stays: a LAN prefix that
/// many homes share.
fn drop_network_addresses(f: &mut NetworkFingerprint) {
    *f = NetworkFingerprint { subnet: f.subnet.take(), ..NetworkFingerprint::default() };
}

/// Every IPv6 address of the link goes: the IPv6 part is cleared as a whole, so a later address
/// field goes too (fails closed). The flag of a failed DAD stays: it is an observer fact.
fn drop_v6_address(l: &mut LinkState) {
    l.v6 = Link6 { ipv6_dad_failed: l.v6.ipv6_dad_failed, ..Link6::default() };
}

/// The addresses of the DHCP server, the DNS servers and the server before; their roles stay.
fn drop_lease_addresses(d: &mut DhcpLeaseEvent) {
    let lease = d.lease.iter_mut().flat_map(|l| l.server.iter_mut().chain(l.dns.iter_mut()));
    lease.chain(d.prev_server.iter_mut()).for_each(|h: &mut LeaseHost| h.addr = None);
}

// ---------- the form rule for free text (task 0491) ----------

/// `s` with every IPv4 or IPv6 address, every MAC or BSSID and every SSID replaced by `[hidden]`:
/// the one masker of free text, `lw_model::mask_text` (task 0492).
pub(crate) fn scrub_text(s: &str) -> Cow<'_, str> {
    lw_model::mask_text(s, lw_model::Audience::Guest)
}

/// [`scrub_text`] on every string of `v`. An object key that is an address goes with its value
/// (`dns_servers` of a report is keyed by the server address). A key made from a MAC-form interface
/// name stays under its alias ([`alias_names`]): a `summary.json` map is keyed by the path
/// (review 0518 r1 f1). A key that holds more private data than that goes with its value.
pub(crate) fn scrub_value(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::String(s) => scrub_in_place(s),
        Value::Array(a) => a.iter_mut().for_each(scrub_value),
        Value::Object(m) => {
            rekey(m, |k| {
                let aliased = lw_model::alias_mac_names(k);
                let clean = matches!(scrub_text(&aliased), Cow::Borrowed(_));
                clean.then(|| aliased.into_owned())
            });
            m.values_mut().for_each(scrub_value);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The keys of `m` as `shown` gives them; `None` drops the entry. Two keys that become one: the
/// first in key order stays (an alias is one word for each kind, so two adapters of one kind
/// share it, as in the support pack: the one word cannot tell them apart).
fn rekey(m: &mut serde_json::Map<String, serde_json::Value>, shown: impl Fn(&str) -> Option<String>) {
    for (k, v) in std::mem::take(m) {
        if let Some(key) = shown(&k) {
            m.entry(key).or_insert(v);
        }
    }
}

/// [`lw_model::alias_mac_names`] on every string and every object key of `v`: a guest reads a
/// MAC-form interface name (`wlx<MAC>`) as its alias wherever it stands, also as the key of a map
/// of paths and in a field that is added later (task 0527, review 0518 r1 f2). Nothing else changes.
pub(crate) fn alias_names(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::String(s) => {
            if let Cow::Owned(t) = lw_model::alias_mac_names(s) {
                *s = t;
            }
        }
        Value::Array(a) => a.iter_mut().for_each(alias_names),
        Value::Object(m) => {
            rekey(m, |k| Some(lw_model::alias_mac_names(k).into_owned()));
            m.values_mut().for_each(alias_names);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// `v` as JSON for `role` in a live route (status, minutes, scan, events): as it is for the owner;
/// another reader gets the aliases of [`alias_names`] and no other change (the form rule of
/// [`json_for`] would hide the subnet that these routes show).
pub(crate) fn aliased_json_for<T: serde::Serialize>(v: &T, role: Role) -> axum::response::Response {
    if role == Role::Owner {
        return super::json_body(v);
    }
    match serde_json::to_value(v) {
        Ok(mut value) => {
            alias_names(&mut value);
            super::json_body(&value)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

/// An envelope of the live feed as JSON `data` of `role`: [`for_role`] and, for a reader that is
/// not the owner, [`alias_names`]. The owner gets the line as it was.
pub(crate) fn feed_event(env: &Envelope, role: Role) -> Option<axum::response::sse::Event> {
    let seen = for_role(env, role);
    let event = axum::response::sse::Event::default();
    if role == Role::Owner {
        return event.json_data(&*seen).ok();
    }
    let mut value = serde_json::to_value(&*seen).ok()?;
    alias_names(&mut value);
    event.json_data(&value).ok()
}

// ---------- the copies of the session routes (task 0491) ----------

/// `v` as JSON for `role`: as it is for the owner; with the form rule on every string for another
/// reader.
pub(crate) fn json_for<T: serde::Serialize>(v: &T, role: Role) -> axum::response::Response {
    if role == Role::Owner {
        return super::json_body(v);
    }
    match serde_json::to_value(v) {
        Ok(mut value) => {
            scrub_value(&mut value);
            super::json_body(&value)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

/// An evidence body (`v`) for `role`: as it is for the owner. Another reader gets the alias of
/// every interface name made from a MAC (an `iface` field at any depth, the names of `paths`: a
/// bundle of a writer before task 0486 keeps them, review 0491 r1 f3), then [`json_for`].
pub(crate) fn evidence_for<T: serde::Serialize>(v: &T, role: Role) -> axum::response::Response {
    if role == Role::Owner {
        return super::json_body(v);
    }
    match serde_json::to_value(v) {
        Ok(mut value) => {
            alias_ifaces(&mut value);
            json_for(&value, role)
        }
        Err(e) => super::internal(e).into_response(),
    }
}

/// [`lw_model::iface_alias`] on every `iface` string and every name of a `paths` list of `v`.
fn alias_ifaces(v: &mut serde_json::Value) {
    use serde_json::Value;
    let alias = |s: &mut String| *s = lw_model::iface_alias(s).into_owned();
    match v {
        Value::Object(m) => m.iter_mut().for_each(|(k, x)| match (k.as_str(), x) {
            ("iface", Value::String(s)) => alias(s),
            ("paths", Value::Array(a)) => a.iter_mut().for_each(|p| {
                if let Value::String(s) = p {
                    alias(s)
                }
            }),
            (_, x) => alias_ifaces(x),
        }),
        Value::Array(a) => a.iter_mut().for_each(alias_ifaces),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The body of `GET /api/report` for `role`. A reader that is not the owner gets no router model;
/// the messages (findings, episode context, headline) get the form rule in [`json_for`].
pub(crate) fn report_body(r: &ReportResponse, role: Role) -> axum::response::Response {
    if role == Role::Owner {
        return super::json_body(r);
    }
    let mut r = r.clone();
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let ReportResponse {
        session: _, from: _, to: _, hours: _, verdict: _, verdict_summary: _, verdict_code: _, verdict_args: _, network_incidents: _,
        load_incidents: _, observer_incidents: _, inconclusive_incidents: _, ifaces: _, episodes: _, episodes_total: _,
        network_episodes_total: _, findings: _, patterns: _, observer_findings: _, observer_trust: _, canary: _, session_blinds: _,
        router, lan: _, kept_from: _, marks: _
    } = &mut r;
    router.iter_mut().for_each(|r| r.model = None);
    json_for(&r, role)
}

/// The report of a session as a reader that is not the owner may see it (the export, the support
/// pack): no router model, no DNS server address, the form rule on every text. Nested parts
/// (episodes, paths) hold numbers, times and messages: their text gets the form rule at output.
pub(crate) fn strip_report(r: &mut Report) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let Report {
        from: _, to: _, hours: _, ifaces: _, episodes: _, causes: _, anomalies: _, patterns, monitor_gaps, router_log_matches,
        findings, findings_msg, patterns_msg, observer_findings_msg, incidents: _, tick_s: _, micro_max_s: _, observer_incidents: _,
        network_incidents: _, load_incidents: _, inconclusive_incidents: _, security_events, last_dhcp_server_change: _,
        outage_start: _, observer_findings, observer_trust: _, session_blinds: _, router, lan: _, dns_servers, tz_offset_s: _,
        kept_from: _, readiness: _
    } = r;
    router.iter_mut().for_each(|r| r.model = None);
    dns_servers.clear();
    for t in [patterns, monitor_gaps, router_log_matches, findings, security_events, observer_findings] {
        t.iter_mut().for_each(scrub_in_place);
    }
    for m in [findings_msg, patterns_msg, observer_findings_msg].into_iter().flatten() {
        scrub_in_place(&mut m.text);
        m.args.values_mut().for_each(scrub_in_place);
    }
}

/// A session of the pack or the comparison as a reader that is not the owner may see it: its meta
/// ([`strip_meta`]) and its report ([`strip_report`]). The network fingerprint stays: the
/// comparison tells from it whether two sessions measured one network; its words get the form rule.
pub(crate) fn strip_session(s: &mut SessionResult) {
    let SessionResult { id: _, label: _, meta, network: _, clock_synced: _, clock_jumps: _, gaps: _, report } = s;
    meta.iter_mut().for_each(strip_meta);
    strip_report(report);
}

/// A row of `GET /api/sessions` for a reader that is not the owner: no note; the summary (free
/// JSON: it holds the ISP hop) gets the form rule.
pub(crate) fn strip_session_entry(e: &mut SessionEntry) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let SessionEntry {
        id: _, current: _, started: _, last_seen: _, host: _, version: _, point: _, label: _, note, duration_s: _, availability_pct: _,
        measured_pct: _, verdict: _, drops_per_h: _, summary
    } = e;
    *note = None;
    summary.iter_mut().for_each(scrub_value);
}

/// The options of a support pack for `role`. A reader that is not the owner gets the strict
/// redaction and never the `admin` pack (it holds the mark notes and the whole bundles): an
/// `admin` request gets the `isp` pack, which says so in its `audience`.
pub(crate) fn pack_opts(opts: &mut SupportOpts, role: Role) {
    if role != Role::Owner {
        opts.redaction = RedactionLevel::Strict;
        if opts.audience == Audience::Admin {
            opts.audience = Audience::Isp;
        }
    }
}

/// The last router audit for a reader that is not the owner (task 0491): no gateway address or MAC,
/// no admin URL (it holds the gateway address), no make, model or firmware, no port or adapter
/// detail; the warnings get the form rule. The time, the adapter name and the uptime stay.
#[cfg(feature = "router-audit")]
pub(crate) fn strip_audit(a: &mut crate::router::RouterAudit) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let crate::router::RouterAudit {
        probed_at: _, gateway_ip, gateway_mac, adapter_used: _, vendor, model, firmware, admin_url, uptime_s: _, ports, details, warnings
    } = a;
    (*gateway_ip, *gateway_mac, *vendor, *model, *firmware, *admin_url) = (None, None, None, None, None, None);
    ports.clear();
    details.clear();
    warnings.iter_mut().for_each(scrub_in_place);
}

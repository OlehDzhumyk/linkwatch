//! The guest copies of the session routes (task 0491): the report, the export, the session list,
//! the support pack, the comparison and the router audit. Split out of `guest_view` (task 0540:
//! size); the rules of the module text of `guest_view` hold here too.

use super::guest_names::{GuestNames, Reader};
use super::guest_places::strip_rf;
use super::guest_view::{json_for, scrub_in_place, scrub_value, strip_meta};
use super::report_types::ReportResponse;
use super::sessions::SessionEntry;
use crate::Role;
use crate::analyze::Report;
use crate::compare::{CompareReport, CorrelatedIncident, PairMatch, SessionRow};
use crate::session::SessionResult;
use crate::support_report::{Audience, RedactionLevel, SupportOpts};
use serde_json::Value;

/// The body of `GET /api/report` for `reader`. A reader that is not the owner gets no router model
/// and its own session id; the messages (findings, episode context, headline) get the rules of
/// [`json_for`].
pub(crate) fn report_body(r: &ReportResponse, reader: &Reader) -> axum::response::Response {
    let Some(names) = reader.names() else { return super::json_body(r) };
    let mut r = r.clone();
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let ReportResponse {
        session, from: _, to: _, hours: _, verdict: _, verdict_summary: _, verdict_code: _, verdict_args: _, network_incidents: _,
        load_incidents: _, observer_incidents: _, inconclusive_incidents: _, ifaces: _, episodes: _, episodes_total: _,
        network_episodes_total: _, findings: _, patterns: _, observer_findings: _, observer_trust: _, canary: _, session_blinds: _,
        router, lan: _, kept_from: _, marks: _
    } = &mut r;
    router.iter_mut().for_each(|r| r.model = None);
    *session = names.session_id(session);
    json_for(&r, reader)
}

/// The report of a session as a reader that is not the owner may see it (the export, the support
/// pack): no router model, no DNS server address; [`GuestNames::hide`] and the form rule on every text.
/// The names go here, in the values: in a finished page a label could be a word of the page.
pub(crate) fn strip_report(r: &mut Report, names: &GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let Report {
        from: _, to: _, hours: _, ifaces: _, episodes, causes: _, anomalies: _, patterns, monitor_gaps, router_log_matches,
        findings, findings_msg, patterns_msg, observer_findings_msg, incidents: _, tick_s: _, micro_max_s: _, observer_incidents: _,
        network_incidents: _, load_incidents: _, inconclusive_incidents: _, security_events, last_dhcp_server_change: _,
        outage_start: _, observer_findings, observer_trust: _, session_blinds: _, router, lan: _, dns_servers, tz_offset_s: _,
        kept_from: _, readiness: _
    } = r;
    let hide = |t: &mut String| {
        // The names first: the form rule can cut a part out of a name.
        names.hide(t).into_iter().for_each(|seen| *t = seen);
        scrub_in_place(t);
    };
    router.iter_mut().for_each(|r| r.model = None);
    dns_servers.clear();
    for t in [patterns, monitor_gaps, router_log_matches, findings, security_events, observer_findings] {
        t.iter_mut().for_each(hide);
    }
    // The context of an episode holds the detail of a host alert.
    episodes.iter_mut().flat_map(|e| &mut e.context).for_each(hide);
    let context = episodes.iter_mut().flat_map(|e| &mut e.context_msg);
    for m in [findings_msg, patterns_msg, observer_findings_msg].into_iter().flatten().chain(context) {
        hide(&mut m.text);
        m.args.values_mut().for_each(hide);
    }
}

/// A session of the pack or the comparison as a reader that is not the owner may see it: its meta
/// ([`strip_meta`]) and its report ([`strip_report`]). The network fingerprint stays: the
/// comparison tells from it whether two sessions measured one network; its words get the form rule.
/// The point of the meta stays the stored one: the estimate of the site plan is looked up by it. It
/// goes in [`strip_compare`]; a guest pack names its rows "Point A", "Point B" (strict redaction).
pub(crate) fn strip_session(s: &mut SessionResult, names: &GuestNames) {
    let SessionResult { id, label, meta, network: _, clock_synced: _, clock_jumps: _, gaps: _, report } = s;
    let host = meta.as_ref().map_or("", |m| m.host.as_str());
    let point = meta.as_ref().and_then(|m| m.point.clone());
    *label = names.session_label(id, point.as_deref(), host);
    *id = names.session_id(id);
    if let Some(m) = meta {
        strip_meta(m, names);
        m.point.clone_from(&point);
    }
    strip_report(report, names);
}

/// The comparison of sessions that [`strip_session`] changed: the points of the rows and of their
/// estimates (task 0840). All other texts are made from the changed labels.
pub(crate) fn strip_compare(c: &mut CompareReport, names: &GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let CompareReport {
        tolerance_s: _, network_matches, clock_warnings: _, clock_warnings_msg: _, sessions, overlap_hours: _, correlated, findings: _,
        findings_msg: _, blinds: _, tz_offset_s: _
    } = c;
    for PairMatch { a: _, b: _, match_kind: _, reason: _, reason_msg: _ } in network_matches {}
    for CorrelatedIncident { start: _, end: _, kind: _, detail: _, affected: _, unaffected: _ } in correlated {}
    for s in sessions {
        #[rustfmt::skip] // One line per few fields: the size rule counts lines.
        let SessionRow {
            id: _, label: _, host: _, point, from: _, to: _, hours: _, iface: _, bands: _, availability_pct: _, outages: _, micro_drops: _,
            stalls: _, outages_per_h: _, micro_per_h: _, gw_rtt_med: _, net_rtt_med: _, loaded_net_rtt_med: _, signal_med: _,
            speed_med_mbps: _, retry_rate_per_min: _, observer_incidents: _, measured: _, not_ranked: _, rf
        } = s;
        point.iter_mut().for_each(|p| *p = names.place(p).into());
        rf.iter_mut().for_each(|r| strip_rf(r, names));
    }
}

/// `summary.json` for a reader that is not the owner: free JSON of any version. The session, the
/// point and the label by their keys, then the rules for free text (it holds the ISP hop, task 0491).
pub(crate) fn strip_summary(v: &mut Value, names: &GuestNames) {
    if let Value::Object(m) = v {
        for key in ["label", "note"] {
            m.remove(key);
        }
        if let Some(id) = m.get_mut("session") {
            *id = id.as_str().map(|s| names.session_id(s)).into();
        }
        if let Some(point) = m.get_mut("point") {
            *point = point.as_str().map(|p| names.place(p)).into();
        }
    }
    names.hide_value(v);
    scrub_value(v);
}

/// A row of `GET /api/sessions` for a reader that is not the owner: no note and no label, a neutral
/// point and its own id (task 0840); the summary by [`strip_summary`].
pub(crate) fn strip_session_entry(e: &mut SessionEntry, names: &GuestNames) {
    #[rustfmt::skip] // One line per few fields: the size rule counts lines.
    let SessionEntry {
        id, current: _, started: _, last_seen: _, host: _, version: _, point, label, note, duration_s: _, availability_pct: _,
        measured_pct: _, verdict: _, drops_per_h: _, summary
    } = e;
    (*label, *note) = (None, None);
    *id = names.session_id(id);
    point.iter_mut().for_each(|p| *p = names.place(p).into());
    summary.iter_mut().for_each(|s| strip_summary(s, names));
}

/// The options of a support pack for `role`. A reader that is not the owner gets the strict
/// redaction and never the `admin` pack (it holds the mark notes and the whole bundles): an
/// `admin` request gets the `isp` pack, which says so in its `audience`.
pub(crate) fn pack_opts(opts: &mut SupportOpts, role: Role) {
    if role != Role::Owner {
        opts.redaction = Some(RedactionLevel::Strict);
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

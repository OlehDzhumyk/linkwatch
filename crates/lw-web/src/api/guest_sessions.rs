//! The guest copies of the session routes (task 0491): the report, the export, the session list,
//! the support pack, the comparison and the router audit. Split out of `guest_view` (task 0540:
//! size); the rules of the module text of `guest_view` hold here too.

use super::guest_view::{json_for, scrub_in_place, scrub_value, strip_meta};
use super::report_types::ReportResponse;
use super::sessions::SessionEntry;
use crate::Role;
use crate::analyze::Report;
use crate::session::SessionResult;
use crate::support_report::{Audience, RedactionLevel, SupportOpts};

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

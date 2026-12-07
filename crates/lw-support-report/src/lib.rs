//! Structured, redacted, localized support & escalation packs (`linkwatch support-report`
//! and `GET /api/support-report`).
//!
//! Pure synthesis module: consumes finished outputs from `analyze`, `compare`, `site`,
//! `router_audit`, and `cve` without duplicating fault-detection thresholds.
//! Never includes `[web] token`, router credentials, SNMP communities, filesystem paths,
//! or per-hour LAN client occupancy series.

// The root of the crate `lw-support-report` (ADR 0007): a surface. The crates below it keep
// the paths they had in the root crate.
use lw_core::{analyze, compare, verdict};
use {lw_model as model, lw_router as router, lw_session as session, lw_site as site};

mod assess;
mod facts;
mod findings;
pub mod i18n;
mod incident_rows;
mod pack_limits;
mod pack_types;
mod points;
mod redact;
pub mod render;

#[cfg(test)]
mod tests;

use crate::analyze::Report;
use crate::compare::{CompareOpts, CompareReport, compare};
use crate::session::SessionResult;
use chrono::Utc;
use facts::PackFacts;
use incident_rows::{AskStamps, IncidentRows};
use lw_core::pack_rules::{self, FaultRules};
use points::{before_after_deltas, build_rows};
use redact::Redactor;

pub use pack_types::{
    AlreadyRuledOut, AskSeverity, ReadinessAssessment, ReadinessLevel, RedactionLevel, SupportAsk, SupportAudience, SupportFormat,
    SupportIncidentRow, SupportInput, SupportLang, SupportOpts, SupportPack,
};
pub use points::SupportPointRow;
pub use render::{render_html, render_markdown};

fn has_evening_lan_surge(sessions: &[SessionResult]) -> bool {
    sessions.iter().any(|s| s.report.findings_msg.iter().any(|m| m.code == "f_lan_evening"))
}

/// Synthesizes a complete support & escalation pack from analyzed session data.
pub fn build_pack(input: &SupportInput<'_>, opts: &SupportOpts) -> SupportPack {
    let lang = opts.lang;
    let redactor = Redactor::new(opts.redaction, input.sessions);

    let cmp_opt: Option<CompareReport> = (input.sessions.len() >= 2).then(|| {
        let mut c = compare(input.sessions.to_vec(), &CompareOpts { tolerance_s: opts.tolerance_s.max(0.0) });
        if let Some(site) = input.site {
            site.attach_rf(&mut c);
        }
        c
    });
    let fixed = cmp_opt.as_ref().and_then(|c| compare::one_path::reconcile(input.sessions, c));
    let input = &SupportInput { sessions: fixed.as_deref().unwrap_or(input.sessions), ..*input };

    let (points, session_rows) = build_rows(input, cmp_opt.as_ref(), &redactor, lang);
    let mut f = PackFacts::collect(input.sessions, &redactor);
    let facts = f.rule_facts(input);
    let rules = FaultRules::judge(&facts, cmp_opt.as_ref());
    let readiness = assess::readiness_words(&pack_rules::readiness(&facts, &rules, opts.audience == SupportAudience::Isp), lang);
    let ruled_out = assess::ruled_out_words(&pack_rules::ruled_out(&facts), lang);

    // Build UTC + local incident table rows (unprovoked non-observer only).
    f.unprovoked_eps.sort_by(|a, b| b.1.time_order(a.1));
    let IncidentRows { rows: incidents, total: incidents_total, docsis_matched_notes, stamps } =
        incident_rows::build(&f.unprovoked_eps, input, &redactor, lang, opts.audience);

    let lan_surge = has_evening_lan_surge(input.sessions);
    let ev = AskEvidence {
        stamps: &stamps,
        has_docsis: !docsis_matched_notes.is_empty(),
        host_continuous_uptime: ruled_out.host_continuous_uptime,
    };
    let mut asks = evidence_asks(opts, &f, &rules, &ev);
    asks.extend(congestion_and_wifi_asks(opts, &f, &rules, &points, lan_surge));
    let security_notes = security(input, opts, &redactor, &mut asks);

    let mut findings = findings::analyzer_findings(cmp_opt.as_ref(), input.sessions, &redactor, lang);
    if (f.evening_speed_collapse || f.evening_rtt_spike) && lan_surge {
        findings.push(i18n::finding_household_evening_surge(lang).into());
    }
    findings.extend(before_after_deltas(&session_rows, lang));

    let evidence = verdict::Evidence {
        other_network: rules.network_mismatch,
        dhcp_server_changed: f.dhcp_server_changed,
        router_resets: f.router_resets,
        wifi_only: rules.wifi_only_fault,
    };
    let mut pack = SupportPack {
        generated_at: Utc::now(),
        audience: opts.audience,
        lang,
        redaction: opts.redaction,
        title: i18n::report_title(lang, opts.audience).into(),
        verdict_headline: pack_headline(input.sessions, evidence, lang),
        methodology: i18n::methodology_lines(lang, f.min_tick_s, f.has_wired(), f.has_wifi(), f.all_ntp_synced),
        readiness,
        ruled_out,
        asks,
        findings,
        session_limits: findings::session_limits(input.sessions, &redactor, lang),
        points,
        incidents,
        incidents_total,
        security_notes,
        free_text_notes: std::mem::take(&mut f.free_text_notes).into_iter().collect(),
        short_text: String::new(),
    };
    pack.short_text = render::render_short_text(&pack);
    pack
}

/// The stamps and notes of the incident table that the evidence asks quote.
struct AskEvidence<'a> {
    stamps: &'a AskStamps,
    has_docsis: bool,
    host_continuous_uptime: bool,
}

/// Evidence-gated asks S1-S4: rogue DHCP, ISP line, router, DNS.
fn evidence_asks(opts: &SupportOpts, f: &PackFacts<'_>, r: &FaultRules, ev: &AskEvidence<'_>) -> Vec<SupportAsk> {
    let (stamps, has_docsis, host_continuous_uptime) = (ev.stamps, ev.has_docsis, ev.host_continuous_uptime);
    let lang = opts.lang;
    let mut asks = Vec::new();
    if f.rogue_dhcp {
        asks.push(SupportAsk {
            code: "local_rogue_dhcp".into(),
            severity: AskSeverity::Critical,
            target: SupportAudience::Admin,
            summary: i18n::ask_rogue_dhcp_sum(lang).into(),
            rationale: i18n::ask_rogue_dhcp_rat(lang).into(),
            evidence_timestamps: Vec::new(),
        });
    }

    let isp_n = f.line_incidents + f.upstream_incidents; // not `internet_problem`: the ISP hop answered
    if (isp_n > 0 || (r.shared_or_line_corr && f.total_net_incidents > 0))
        && !r.wifi_only_fault
        && !r.load_only_fault
        && !r.network_mismatch
    {
        asks.push(incident_rows::isp_line_ask(lang, stamps, [isp_n, f.line_incidents], has_docsis));
    }

    if (f.router_incidents > 0 || f.router_resets > 0) && !r.network_mismatch {
        let target = if opts.audience == SupportAudience::Isp { SupportAudience::Isp } else { SupportAudience::Admin };
        asks.push(SupportAsk {
            code: "replace_or_inspect_router".into(),
            severity: AskSeverity::High,
            target,
            summary: i18n::ask_router_sum(lang).into(),
            rationale: i18n::ask_router_rat(lang, f.router_incidents, f.router_resets, host_continuous_uptime),
            evidence_timestamps: stamps.router(),
        });
    }

    if f.dns_incidents > 0 && !r.network_mismatch {
        asks.push(SupportAsk {
            code: "dns_resolver_check".into(),
            severity: AskSeverity::Medium,
            target: if opts.audience == SupportAudience::Admin { SupportAudience::Admin } else { SupportAudience::Isp },
            summary: i18n::ask_dns_sum(lang).into(),
            rationale: i18n::ask_dns_rat(lang, f.dns_incidents),
            evidence_timestamps: stamps.dns(),
        });
    }
    asks
}

/// Asks S5-S6: bufferbloat, evening congestion, Wi-Fi placement.
fn congestion_and_wifi_asks(
    opts: &SupportOpts,
    f: &PackFacts<'_>,
    r: &FaultRules,
    points: &[SupportPointRow],
    lan_surge: bool,
) -> Vec<SupportAsk> {
    let lang = opts.lang;
    let mut asks = Vec::new();
    let bufferbloat = f.loaded_rtt_peak.is_some_and(|l| pack_limits::is_bufferbloat(l, f.idle_rtt_med)) || f.total_load_incidents > 0;
    if bufferbloat {
        let sev = if r.load_only_fault { AskSeverity::Medium } else { AskSeverity::Info };
        let target = if opts.audience == SupportAudience::Admin { SupportAudience::Admin } else { SupportAudience::Isp };
        asks.push(SupportAsk {
            code: "sqm_or_bridge_mode".into(),
            severity: sev,
            target,
            summary: i18n::ask_bufferbloat_sum(lang).into(),
            rationale: i18n::ask_bufferbloat_rat(lang, f.loaded_rtt_peak, f.idle_rtt_med, f.total_load_incidents),
            evidence_timestamps: f.load_eps_ts.iter().take(5).cloned().collect(),
        });
    }

    if (f.evening_speed_collapse || f.evening_rtt_spike) && !lan_surge && f.has_wired() {
        asks.push(SupportAsk {
            code: "isp_evening_congestion".into(),
            severity: AskSeverity::Medium,
            target: SupportAudience::Isp,
            summary: i18n::ask_evening_congestion_sum(lang).into(),
            rationale: i18n::ask_evening_congestion_rat(lang).into(),
            evidence_timestamps: Vec::new(),
        });
    }

    if r.wifi_symptoms && (!r.no_upstream_outages || r.wifi_only_fault || opts.audience != SupportAudience::Isp) {
        asks.extend(wifi_asks(opts, f, r, points));
    }
    asks
}

/// The Wi-Fi asks: a wired AP for the landlord, or channel and placement for the admin.
fn wifi_asks(opts: &SupportOpts, f: &PackFacts<'_>, r: &FaultRules, points: &[SupportPointRow]) -> Vec<SupportAsk> {
    let lang = opts.lang;
    if opts.audience == SupportAudience::Landlord || r.wifi_only_fault {
        let max_walls = points.iter().filter_map(|p| p.walls_crossed).max();
        let max_loss = points.iter().filter_map(|p| p.obstacle_loss_db).reduce(f64::max);
        vec![
            SupportAsk {
                code: "landlord_wired_hallway_ap".into(),
                severity: AskSeverity::High,
                target: SupportAudience::Landlord,
                summary: i18n::ask_landlord_poe_sum(lang).into(),
                rationale: i18n::ask_landlord_poe_rat(lang, max_walls, max_loss),
                evidence_timestamps: Vec::new(),
            },
            SupportAsk {
                code: "landlord_avoid_wireless_repeaters".into(),
                severity: AskSeverity::Medium,
                target: SupportAudience::Landlord,
                summary: i18n::ask_landlord_no_repeater_sum(lang).into(),
                rationale: i18n::ask_landlord_no_repeater_rat(lang).into(),
                evidence_timestamps: Vec::new(),
            },
        ]
    } else if opts.audience == SupportAudience::Admin {
        vec![SupportAsk {
            code: "admin_wifi_channel_placement".into(),
            severity: AskSeverity::Medium,
            target: SupportAudience::Admin,
            summary: i18n::ask_admin_wifi_sum(lang).into(),
            rationale: i18n::ask_admin_wifi_rat(lang, f.worst_signal, f.max_retry_rate),
            evidence_timestamps: Vec::new(),
        }]
    } else {
        Vec::new()
    }
}

/// Security & hardware audit findings (S7): the hardening ask and the security notes.
fn security(input: &SupportInput<'_>, opts: &SupportOpts, redactor: &Redactor, asks: &mut Vec<SupportAsk>) -> Vec<String> {
    let lang = opts.lang;
    let mut security_notes = Vec::new();
    let risky_ports: Vec<&crate::router::PortCheck> = input
        .router_audit
        .map(|a| a.ports.iter().filter(|p| p.open && matches!(p.risk.as_str(), "high" | "warn")).collect())
        .unwrap_or_default();
    let cve_kevs = input.cve.map_or(0, |c| c.kev_count);
    let cve_total = input.cve.map_or(0, |c| c.total);
    if !risky_ports.is_empty() || cve_total > 0 {
        let port_list: Vec<String> = risky_ports.iter().map(|p| format!("{}/{}", p.service, p.port)).collect();
        asks.push(SupportAsk {
            code: "admin_firmware_hardening".into(),
            severity: if cve_kevs > 0 || risky_ports.iter().any(|p| p.risk == "high") { AskSeverity::High } else { AskSeverity::Medium },
            target: SupportAudience::Admin,
            summary: i18n::ask_sec_hardening_sum(lang).into(),
            rationale: i18n::ask_sec_hardening_rat(lang, &port_list, cve_total, cve_kevs),
            evidence_timestamps: Vec::new(),
        });
        security_notes.push(redactor.text(&i18n::ask_sec_hardening_rat(lang, &port_list, cve_total, cve_kevs)));
    } else if opts.audience == SupportAudience::Admin && input.router_audit.is_none() {
        security_notes.push(i18n::sec_passive_scope_only(lang).into());
    }
    for s in input.sessions {
        for ev in &s.report.security_events {
            security_notes.push(redactor.text(ev));
        }
    }
    security_notes
}

/// The headline of the web report over all sessions, with the evidence of the pack (ADR 0002,
/// task 0217): `verdict` makes it, the pack only translates it.
fn pack_headline(sessions: &[SessionResult], evidence: verdict::Evidence, lang: SupportLang) -> String {
    let mut basis = verdict::basis(&headline_report(sessions));
    basis.counts.evidence = evidence;
    i18n::headline_text(lang, &basis.headline(None))
}

/// The sessions as one [`Report`] for `verdict::headline`: all interfaces and episodes, the sum of
/// every incident count and the `f_degraded` findings. The counts are the ones of the reports, so
/// the pack and the web report count alike.
fn headline_report(sessions: &[SessionResult]) -> Report {
    let mut r = Report::default();
    for s in sessions {
        r.ifaces.extend(s.report.ifaces.iter().cloned());
        r.episodes.extend(s.report.episodes.iter().cloned());
        r.network_incidents += s.report.network_incidents;
        r.observer_incidents += s.report.observer_incidents;
        r.load_incidents += s.report.load_incidents;
        r.inconclusive_incidents += s.report.inconclusive_incidents;
        r.findings_msg.extend(s.report.findings_msg.iter().filter(|m| m.code == "f_degraded").cloned());
    }
    r
}

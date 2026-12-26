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

mod asks;
mod assess;
mod evidence; // task 0427 part b
mod facts;
mod findings;
pub mod i18n;
mod incident_rows;
mod marks; // task 0428
mod pack_types;
mod points;
mod redact;
pub mod render;

#[cfg(test)]
mod tests;

use crate::analyze::Report;
use crate::compare::{CompareOpts, CompareReport, compare};
use crate::session::SessionResult;
use asks::AskWords;
use chrono::Utc;
use facts::PackFacts;
use incident_rows::IncidentRows;
use lw_core::pack_rules::{self, AskKind, FaultRules};
use points::{before_after_deltas, build_rows};
use redact::Redactor;

pub use evidence::{PackEvidence, SupportEvidence, SupportEvidenceEvent, SupportEvidencePath, SupportEvidenceSample, SupportLogFact};
pub use lw_core::pack_rules::{Audience, Severity};
pub use marks::SupportMark;
pub use pack_types::{
    AlreadyRuledOut, ReadinessAssessment, ReadinessLevel, RedactionLevel, SupportAsk, SupportFormat, SupportIncidentRow, SupportInput,
    SupportLang, SupportOpts, SupportPack,
};
pub use points::SupportPointRow;
pub use render::{render_html, render_markdown};

/// Synthesizes a complete support & escalation pack from analyzed session data.
pub fn build_pack(input: &SupportInput<'_>, opts: &SupportOpts) -> SupportPack {
    let lang = opts.lang;
    let level = opts.level();
    let redactor = Redactor::new(level, input.sessions);
    let named = redactor.name_sessions(input.sessions, i18n::point_word(lang));
    let input = &SupportInput { sessions: named.as_deref().unwrap_or(input.sessions), ..*input };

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
    let polluted_cable = facts.cable_only_polluted();
    let due_readiness = pack_rules::readiness(&facts, &rules, opts.audience == Audience::Isp);
    let readiness = assess::readiness_words(&due_readiness, lang, polluted_cable);
    let ruled_out = assess::ruled_out_words(&pack_rules::ruled_out(&facts), lang, polluted_cable);

    // Build UTC + local incident table rows (unprovoked non-observer only).
    f.unprovoked_eps.sort_by(|a, b| b.1.time_order(a.1));
    let IncidentRows { rows: incidents, spans, total: incidents_total, docsis_matched_notes, stamps } =
        incident_rows::build(&f.unprovoked_eps, input, &redactor, lang, opts.audience);

    let due = pack_rules::asks(&facts, &rules, opts.audience);
    let words = AskWords {
        lang,
        input,
        f: &f,
        points: &points,
        stamps: &stamps,
        has_docsis: !docsis_matched_notes.is_empty(),
        host_continuous_uptime: ruled_out.host_continuous_uptime,
    };
    let asks = due.iter().map(|a| words.ask(a)).collect();
    let hardening = due.iter().any(|a| a.kind == AskKind::FirmwareHardening);
    let security_notes = asks::security_notes(input, opts, &redactor, hardening);

    let mut findings = findings::analyzer_findings(cmp_opt.as_ref(), input.sessions, opts.audience, &redactor, lang);
    if facts.evening.household_surge() {
        findings.push(i18n::finding_household_evening_surge(lang).into());
    }
    findings.extend(before_after_deltas(&session_rows, &points, lang));

    let limits = findings::session_limits(input.sessions, &redactor, lang);
    let evidence = verdict::Evidence {
        other_network: rules.network_mismatch,
        dhcp_server_changed: f.dhcp_server_changed,
        router_resets: f.router_resets,
        wifi_only: rules.wifi_only_fault,
    };
    let method_facts = i18n::MethodFacts { wired: f.has_wired(), wifi: f.has_wifi(), polluted_cable, clock: f.clock };
    let mut pack = SupportPack {
        generated_at: Utc::now(),
        audience: opts.audience,
        lang,
        redaction: level,
        title: i18n::report_title(lang, opts.audience).into(),
        verdict_headline: pack_headline(input.sessions, evidence, lang),
        methodology: i18n::methodology_lines(lang, f.tick, method_facts),
        readiness,
        ruled_out,
        asks,
        findings,
        session_limits: limits.all,
        ticket_limits: limits.ticket,
        points,
        incidents,
        incidents_total,
        security_notes,
        free_text_notes: std::mem::take(&mut f.free_text_notes).into_iter().collect(),
        short_text: String::new(),
        evidence: None,
        marks: None,
        listed: spans,
    };
    pack.add_evidence(&opts.evidence); // also renders the ticket text
    pack
}

/// The headline of the web report over all sessions, with the evidence of the pack (ADR 0002,
/// task 0217): `verdict` makes it, the pack only translates it. A path name made from a MAC
/// becomes its alias (ADR 0018 D5 rule 2, task 0490).
fn pack_headline(sessions: &[SessionResult], evidence: verdict::Evidence, lang: SupportLang) -> String {
    let mut basis = verdict::basis(&headline_report(sessions));
    basis.counts.evidence = evidence;
    basis.counts.all_points_polluted = pack_rules::every_point_polluted(sessions);
    basis.counts.only_polluted_measured = pack_rules::only_polluted_measured(sessions);
    model::alias_mac_names(&i18n::headline_text(lang, &basis.headline(None))).into_owned()
}

/// The counted sessions as one [`Report`] for `verdict::headline`: all interfaces and episodes, the
/// sum of every incident count and the `f_degraded` findings. The counts are the ones of the
/// reports, so the pack and the web report count alike. A polluted point gives nothing (rule M15,
/// task 0413); with every point polluted the report is empty ([`pack_headline`] says so).
fn headline_report(sessions: &[SessionResult]) -> Report {
    let mut r = Report::default();
    for s in pack_rules::counted_sessions(sessions) {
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

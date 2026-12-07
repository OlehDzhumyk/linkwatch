//! Structured, redacted, localized support & escalation packs (`linkwatch support-report`
//! and `GET /api/support-report`).
//!
//! Pure synthesis module: consumes finished outputs from `analyze`, `compare`, `site`,
//! `router_audit`, and `cve` without duplicating fault-detection thresholds.
//! Never includes `[web] token`, router credentials, SNMP communities, filesystem paths,
//! or per-hour LAN client occupancy series.

// The root of the crate `lw-support-report` (ADR 0007): a surface. The crates below it keep
// the paths they had in the root crate.
use lw_core::{analyze, compare, limits, verdict};
use {lw_model as model, lw_router as router, lw_session as session, lw_site as site};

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
use crate::compare::{CompareOpts, CompareReport, CorrelatedKind, NetworkMatch, compare};
use crate::session::SessionResult;
use chrono::Utc;
use facts::PackFacts;
use incident_rows::{AskStamps, IncidentRows};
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

/// The fault rules of the pack, judged from its facts and the comparison of its sessions.
/// ADR 0001 debt (tasks/0341 Follow-ups): these rules belong in `lw-core`.
struct FaultRules {
    network_mismatch: bool,
    has_wired: bool,
    has_wifi: bool,
    shared_or_line_corr: bool,
    no_upstream_outages: bool,
    wifi_symptoms: bool,
    wifi_only_fault: bool,
    load_only_fault: bool,
    has_concurrent_dual_observers: bool,
}

impl FaultRules {
    fn judge(f: &PackFacts<'_>, cmp_opt: Option<&CompareReport>) -> Self {
        let network_mismatch = cmp_opt.is_some_and(|c| c.network_matches.iter().any(|m| m.match_kind == NetworkMatch::Different));

        let has_wired = f.wired_count > 0;
        let has_wifi = f.wifi_count > 0;
        let shared_or_line_corr = cmp_opt.is_some_and(|c| c.correlated.iter().any(|ci| matches!(ci.kind, CorrelatedKind::SharedOutage)));
        let wifi_only_corr = cmp_opt
            .is_some_and(|c| c.correlated.iter().any(|ci| matches!(ci.kind, CorrelatedKind::LocalOnly | CorrelatedKind::WifiOnlyOutage)));

        let no_upstream_outages = f.router_incidents == 0 && f.beyond_router == 0 && f.dns_incidents == 0 && !shared_or_line_corr;
        // Symptoms give Wi-Fi advice; only a network-caused Wi-Fi incident makes a Wi-Fi fault (task 0217).
        let weak_signal = f.worst_signal.is_some_and(limits::is_weak_signal);
        let wifi_symptoms =
            f.wifi_incidents > 0 || wifi_only_corr || weak_signal || f.max_retry_rate.is_some_and(limits::is_high_retry_rate);
        // A Wi-Fi incident, or a network-caused incident of a Wi-Fi path while another session's
        // path stayed up (a one-path session names its incidents `SinglePath`).
        let wifi_failed = f.wifi_incidents > 0 || (wifi_only_corr && f.wifi_path_incidents > 0);
        // Mixed incidents are not upstream outages, but they say the cable failed too: not a Wi-Fi-only fault.
        let wifi_only_fault = !network_mismatch
            && has_wired
            && f.wired_healthy == f.wired_count
            && no_upstream_outages
            && f.mixed_incidents == 0
            && wifi_failed;
        let load_only_fault = f.total_net_incidents == 0 && f.total_load_incidents > 0 && !shared_or_line_corr;

        let has_concurrent_dual_observers = cmp_opt.is_some_and(|c| c.overlap_hours >= pack_limits::MIN_OVERLAP_HOURS && f.all_ntp_synced);
        Self {
            network_mismatch,
            has_wired,
            has_wifi,
            shared_or_line_corr,
            no_upstream_outages,
            wifi_symptoms,
            wifi_only_fault,
            load_only_fault,
            has_concurrent_dual_observers,
        }
    }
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
    let rules = FaultRules::judge(&f, cmp_opt.as_ref());
    let readiness = readiness(input, opts, &f, &rules);
    let ruled_out = ruled_out(input, lang, &f, &rules);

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
        methodology: i18n::methodology_lines(lang, f.min_tick_s, rules.has_wired, rules.has_wifi, f.all_ntp_synced),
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

/// The readiness of the pack: its warnings, the level and whether an ISP line ticket is wrong.
fn readiness(input: &SupportInput<'_>, opts: &SupportOpts, f: &PackFacts<'_>, r: &FaultRules) -> ReadinessAssessment {
    let lang = opts.lang;
    let mut warning_codes: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut warn = |code: &str, text: String| {
        warning_codes.push(code.into());
        warnings.push(text);
    };
    if input.sessions.is_empty() {
        warn("warn_no_sessions", i18n::warn_no_sessions(lang).into());
    }
    if r.network_mismatch {
        warn("warn_network_mismatch", i18n::warn_network_mismatch(lang).into());
    }
    if f.max_hours > 0.0 && f.max_hours < pack_limits::SHORT_RUN_HOURS {
        warn("warn_short_run", i18n::warn_short_run(lang, f.max_hours));
    }
    if opts.audience == SupportAudience::Isp && !r.has_wired && r.has_wifi && !r.wifi_only_fault {
        warn("warn_wifi_only_for_isp", i18n::warn_wifi_only_for_isp(lang).into());
    }
    if f.any_power_save {
        warn("warn_power_save", i18n::warn_power_save(lang).into());
    }
    if f.any_polluted {
        warn("warn_observer_polluted", i18n::warn_observer_polluted(lang).into());
    }
    if !f.all_ntp_synced && !input.sessions.is_empty() {
        warn("warn_ntp_unsynced", i18n::warn_ntp_unsynced(lang).into());
    }
    if f.any_gaps {
        warn("warn_monitor_gaps", i18n::warn_monitor_gaps(lang).into());
    }

    let mut do_not_file_isp_line_ticket = false;
    let mut suggested_audience = None;
    if opts.audience == SupportAudience::Isp {
        let redirect = if r.wifi_only_fault {
            Some((SupportAudience::Landlord, "warn_isp_line_healthy_wifi_only", i18n::warn_isp_line_healthy_wifi_only(lang)))
        } else if r.load_only_fault {
            Some((SupportAudience::Admin, "warn_load_provoked_only", i18n::warn_load_provoked_only(lang)))
        } else if f.rogue_dhcp {
            Some((SupportAudience::Admin, "warn_rogue_dhcp_local", i18n::warn_rogue_dhcp_local(lang)))
        } else {
            None
        };
        if let Some((audience, code, text)) = redirect {
            do_not_file_isp_line_ticket = true;
            suggested_audience = Some(audience);
            warn(code, text.into());
        }
    }
    let level = readiness_level(input, opts, f, r);
    ReadinessAssessment { level, warnings, warning_codes, do_not_file_isp_line_ticket, suggested_audience }
}

fn readiness_level(input: &SupportInput<'_>, opts: &SupportOpts, f: &PackFacts<'_>, r: &FaultRules) -> ReadinessLevel {
    let is_low = input.sessions.is_empty()
        || r.network_mismatch
        || f.max_hours < pack_limits::SHORT_RUN_HOURS
        || (opts.audience == SupportAudience::Isp && !r.has_wired)
        || f.any_power_save
        || f.any_polluted
        || !f.all_ntp_synced
        || f.any_gaps;
    let is_high = !is_low && f.max_hours >= pack_limits::HIGH_READINESS_HOURS && (f.dual_path || r.has_concurrent_dual_observers);
    if is_low {
        ReadinessLevel::Low
    } else if is_high {
        ReadinessLevel::High
    } else {
        ReadinessLevel::Medium
    }
}

/// Already Ruled Out (strictly observed facts).
fn ruled_out(input: &SupportInput<'_>, lang: SupportLang, f: &PackFacts<'_>, r: &FaultRules) -> AlreadyRuledOut {
    let audit_has_uptime = input.router_audit.and_then(|a| a.uptime_s).is_some_and(|u| u >= pack_limits::MIN_ROUTER_UPTIME_S);
    let wired_ethernet_tested = r.has_wired;
    let ntp_clock_synced = f.all_ntp_synced && !input.sessions.is_empty();
    let wifi_power_save_off = r.has_wifi && !f.any_power_save;
    let router_zero_reboots = f.router_resets == 0 && (f.has_router_telemetry || audit_has_uptime);
    let observer_faults_excluded = !input.sessions.is_empty();
    let load_incidents_excluded = !input.sessions.is_empty();
    let host_continuous_uptime = !input.sessions.is_empty() && !f.any_gaps;

    let mut items = Vec::new();
    if wired_ethernet_tested {
        items.push(i18n::ro_wired(lang).into());
    }
    if ntp_clock_synced {
        items.push(i18n::ro_ntp(lang).into());
    }
    if wifi_power_save_off {
        items.push(i18n::ro_power_save_off(lang).into());
    }
    if router_zero_reboots {
        items.push(i18n::ro_router_uptime(lang).into());
    }
    if host_continuous_uptime {
        items.push(i18n::ro_host_uptime(lang).into());
    }
    if observer_faults_excluded {
        items.push(i18n::ro_observer_excluded(lang, f.total_obs_incidents));
    }
    if load_incidents_excluded && f.total_load_incidents > 0 {
        items.push(i18n::ro_load_excluded(lang, f.total_load_incidents));
    }
    AlreadyRuledOut {
        wired_ethernet_tested,
        ntp_clock_synced,
        wifi_power_save_off,
        router_zero_reboots,
        observer_faults_excluded,
        load_incidents_excluded,
        host_continuous_uptime,
        items,
    }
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

    if (f.evening_speed_collapse || f.evening_rtt_spike) && !lan_surge && r.has_wired {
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

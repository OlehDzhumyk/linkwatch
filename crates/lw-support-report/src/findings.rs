//! The analyzer messages that the pack repeats: findings and session limits. LAN occupancy is
//! left out at every redaction level (checks S5/S12).

use super::SupportLang;
use super::i18n;
use super::redact::Redactor;
use crate::analyze::attribution::BlindCause;
use crate::analyze::coverage_limits;
use crate::compare::{CompareReport, NetworkMatch};
use crate::model::Msg;
use crate::pack_rules::{Audience, is_finding_for};
use crate::session::SessionResult;

pub(super) fn is_lan_finding_code(code: &str) -> bool {
    matches!(code, "f_lan" | "f_lan_evening" | "c_lan")
}

/// The findings of the comparison, or of the one session when there is nothing to compare. A
/// comparison also repeats [`session_facts`]. A host note that is not for `audience` is left out.
pub(super) fn analyzer_findings(
    cmp: Option<&CompareReport>,
    sessions: &[SessionResult],
    audience: Audience,
    redactor: &Redactor,
    lang: SupportLang,
) -> Vec<String> {
    let msgs = match cmp {
        Some(cmp) => cmp.findings_msg.as_slice(),
        None => sessions.first().map_or(&[][..], |s| s.report.findings_msg.as_slice()),
    };
    let mut out: Vec<String> = msgs
        .iter()
        .filter(|m| !is_lan_finding_code(&m.code) && is_finding_for(audience, &m.code))
        .map(|m| redactor.text(&i18n::message(lang, &with_match_reasons(m, cmp, lang))))
        .collect();
    if cmp.is_some() {
        out.extend(session_facts(sessions, redactor, lang));
    }
    out
}

/// The findings of one session that a pack of more sessions repeats, each with its point: a
/// network change that ended the session (task 0442), the measured speed (task 0200) and a channel
/// much busier than usual, which explains outages that judge no router and no line (task 0636). The
/// comparison has no finding of one session.
fn is_session_fact(code: &str) -> bool {
    matches!(code, "f_network_changed" | "f_speed" | "f_speed_one" | "f_busy_raised" | "f_busy_raised_signal")
}

/// One line for each [`is_session_fact`] finding of each session.
fn session_facts(sessions: &[SessionResult], redactor: &Redactor, lang: SupportLang) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, s) in sessions.iter().enumerate() {
        for msg in s.report.findings_msg.iter().filter(|m| is_session_fact(&m.code)) {
            let point = redactor.point_label(idx, &s.label, i18n::point_word(lang));
            out.push(format!("{point}: {}", redactor.text(&i18n::message(lang, msg))));
        }
    }
    out
}

/// The network match findings carry English reason texts as arguments: translate those first.
fn with_match_reasons(m: &Msg, cmp: Option<&CompareReport>, lang: SupportLang) -> Msg {
    let mut out = m.clone();
    let Some(cmp) = cmp.filter(|_| lang != SupportLang::En) else { return out };
    match m.code.as_str() {
        "cf_same_net" | "cf_likely_net" => {
            if let Some(weakest) = cmp.weakest_match() {
                out.args.insert("reason".into(), i18n::message(lang, &weakest.reason_msg));
            }
        }
        "cf_diff_net" => {
            let list: Vec<String> = cmp
                .network_matches
                .iter()
                .filter(|p| p.match_kind == NetworkMatch::Different)
                .map(|p| format!("{} / {}: {}", p.a, p.b, i18n::message(lang, &p.reason_msg)))
                .collect();
            out.args.insert("list".into(), list.join("; "));
        }
        _ => {}
    }
    out
}

/// The limits of the sessions as text.
pub(super) struct Limits {
    /// Each limit of each session, with its point when there is more than one session.
    pub(super) all: Vec<String>,
    /// The same for the ticket text, with one line for all paths whose router did not answer: one
    /// line for each of 5 points left no room for the actions and the evidence (task 0525).
    pub(super) ticket: Vec<String>,
}

/// What each session cannot prove: `Report::session_blinds`, the list of the web report, then
/// the limits of docs/LIMITS.md that apply.
pub(super) fn session_limits(sessions: &[SessionResult], redactor: &Redactor, lang: SupportLang) -> Limits {
    let mut all = Vec::new();
    let mut ticket = Vec::new();
    let silent = silent_routers(sessions, redactor, lang);
    let mut silent_line = silent.clone();
    for (idx, s) in sessions.iter().enumerate() {
        let coverage = coverage_limits(&s.report);
        let blinds = s.report.session_blinds.iter().map(|b| (b.by == BlindCause::GatewaySilent, &b.msg));
        for (gateway, msg) in blinds.chain(coverage.iter().map(|m| (false, m))) {
            let text = redactor.text(&i18n::message(lang, msg));
            let line =
                if sessions.len() > 1 { format!("{}: {text}", redactor.point_label(idx, &s.label, i18n::point_word(lang))) } else { text };
            if gateway && silent.is_some() {
                ticket.extend(silent_line.take());
            } else {
                ticket.push(line.clone());
            }
            all.push(line);
        }
    }
    Limits { all, ticket }
}

/// One limit line for all paths whose router did not answer, each with its point when there is
/// more than one session; `None` for fewer than two such paths.
fn silent_routers(sessions: &[SessionResult], redactor: &Redactor, lang: SupportLang) -> Option<String> {
    let mut paths = 0;
    let mut places = Vec::new();
    for (idx, s) in sessions.iter().enumerate() {
        let blinds = s.report.session_blinds.iter().filter(|b| b.by == BlindCause::GatewaySilent);
        let ifaces: Vec<&str> = blinds.filter_map(|b| b.msg.args.get("iface")).map(String::as_str).collect();
        paths += ifaces.len();
        let ifaces = redactor.text(&ifaces.join(", "));
        if sessions.len() == 1 {
            places.push(ifaces);
        } else if !ifaces.is_empty() {
            places.push(format!("{} ({ifaces})", redactor.point_label(idx, &s.label, i18n::point_word(lang))));
        }
    }
    let msg = lw_model::msg!(
        "sb_gateway_silent_points",
        "{list}: the router did not answer enough probes, so the router layer is not measured there. Some routers do not answer such probes; that alone is no fault.",
        list = places.join(", ")
    );
    (paths > 1).then(|| i18n::message(lang, &msg))
}

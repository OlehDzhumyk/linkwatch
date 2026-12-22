//! The analyzer messages that the pack repeats: findings and session limits. LAN occupancy is
//! left out at every redaction level (checks S5/S12).

use super::SupportLang;
use super::i18n;
use super::redact::Redactor;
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
/// network change that ended the session (task 0442) and the measured speed (task 0200). The
/// comparison has no finding of one session.
fn is_session_fact(code: &str) -> bool {
    matches!(code, "f_network_changed" | "f_speed" | "f_speed_one")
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
        "cf_same_net" => {
            if let Some(first) = cmp.network_matches.first() {
                out.args.insert("reason".into(), i18n::message(lang, &first.reason_msg));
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

/// What each session cannot prove: `Report::session_blinds`, the list of the web report, then
/// the limits of docs/LIMITS.md that apply. With more than one session each limit names its point.
pub(super) fn session_limits(sessions: &[SessionResult], redactor: &Redactor, lang: SupportLang) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, s) in sessions.iter().enumerate() {
        let coverage = coverage_limits(&s.report);
        for msg in s.report.session_blinds.iter().map(|b| &b.msg).chain(&coverage) {
            let text = redactor.text(&i18n::message(lang, msg));
            out.push(if sessions.len() > 1 {
                format!("{}: {text}", redactor.point_label(idx, &s.label, i18n::point_word(lang)))
            } else {
                text
            });
        }
    }
    out
}

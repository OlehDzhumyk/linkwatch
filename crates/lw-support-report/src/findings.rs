//! The analyzer messages that the pack repeats: findings and session limits. LAN occupancy is
//! left out at every redaction level (checks S5/S12).

use super::SupportLang;
use super::i18n;
use super::points::has_measured_time;
use super::redact::Redactor;
use crate::compare::{CompareReport, NetworkMatch};
use crate::model::Msg;
use crate::session::SessionResult;

pub(super) fn is_lan_finding_code(code: &str) -> bool {
    matches!(code, "f_lan" | "f_lan_evening" | "c_lan")
}

/// The findings of the comparison, or of the one session when there is nothing to compare.
pub(super) fn analyzer_findings(
    cmp: Option<&CompareReport>,
    sessions: &[SessionResult],
    redactor: &Redactor,
    lang: SupportLang,
) -> Vec<String> {
    let msgs = match cmp {
        Some(cmp) => cmp.findings_msg.as_slice(),
        None => sessions.first().map_or(&[][..], |s| s.report.findings_msg.as_slice()),
    };
    msgs.iter()
        .filter(|m| !is_lan_finding_code(&m.code) && !quotes_unmeasured_point(m, sessions))
        .map(|m| redactor.text(&i18n::message(lang, &with_match_reasons(m, cmp, lang))))
        .collect()
}

/// The best/worst comparison reads 0.0 for a session without a tick with probes. Do not repeat
/// it when it names such a session.
fn quotes_unmeasured_point(m: &Msg, sessions: &[SessionResult]) -> bool {
    m.code == "cf_best_worst"
        && sessions
            .iter()
            .filter(|s| !has_measured_time(&s.report))
            .any(|s| ["best", "worst"].iter().any(|k| m.args.get(*k) == Some(&s.label)))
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

/// What each session cannot prove (`Report::session_blinds`, the list of the web report). With
/// more than one session each limit names its point.
pub(super) fn session_limits(sessions: &[SessionResult], redactor: &Redactor, lang: SupportLang) -> Vec<String> {
    let mut out = Vec::new();
    for (idx, s) in sessions.iter().enumerate() {
        for blind in &s.report.session_blinds {
            let text = redactor.text(&i18n::message(lang, &blind.msg));
            out.push(if sessions.len() > 1 {
                format!("{}: {text}", redactor.point_label(idx, &s.label, i18n::point_word(lang)))
            } else {
                text
            });
        }
    }
    out
}

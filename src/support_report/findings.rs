//! The analyzer findings that the pack repeats. LAN occupancy is left out at every redaction
//! level (checks S5/S12).

use super::redact::Redactor;
use crate::compare::CompareReport;
use crate::session::SessionResult;

pub(super) fn is_lan_finding_code(code: &str) -> bool {
    matches!(code, "f_lan" | "f_lan_evening" | "c_lan")
}

/// The findings of the comparison, or of the one session when there is nothing to compare.
pub(super) fn analyzer_findings(cmp: Option<&CompareReport>, sessions: &[SessionResult], redactor: &Redactor) -> Vec<String> {
    let msgs = match cmp {
        Some(cmp) => cmp.findings_msg.as_slice(),
        None => sessions.first().map_or(&[][..], |s| s.report.findings_msg.as_slice()),
    };
    msgs.iter().filter(|m| !is_lan_finding_code(&m.code)).map(|m| redactor.text(&m.text)).collect()
}

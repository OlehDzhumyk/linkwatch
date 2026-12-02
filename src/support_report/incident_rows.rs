//! The incident table of the support pack: one row per episode, with its time in UTC and in the
//! UTC offset of the session that recorded it, and the time lists that the asks quote.

use super::{
    AskSeverity, SupportAsk, SupportAudience, SupportIncidentRow, SupportInput, SupportLang, i18n, is_lan_finding_code, redact::Redactor,
};
use crate::analyze::{Episode, Report, router_log_near};
use crate::model::Verdict;
use chrono::{DateTime, FixedOffset, Utc};

/// Rows of the incident table are limited to this many, newest first.
const MAX_ROWS: usize = 50;
/// An ask quotes at most this many times, newest first.
const MAX_QUOTED: usize = 5;

/// The table and the evidence lists built from the same episodes.
pub(super) struct IncidentRows {
    pub rows: Vec<SupportIncidentRow>,
    pub docsis_matched_notes: Vec<String>,
    pub isp_timestamps: IspStamps,
    pub dns_timestamps: Vec<String>,
    pub router_timestamps: Vec<String>,
}

/// Times of the episodes that the ISP ask can quote, newest first. `internet_problem` episodes
/// are not here: the ISP hop answered, so the ask has nothing to send to the access line.
#[derive(Default)]
pub(super) struct IspStamps {
    line: Vec<String>,
    upstream: Vec<String>,
}

impl IspStamps {
    /// The times of all `eps`, not only of the rows of the table: an episode older than the newest
    /// `MAX_ROWS` is not a row, but the ask still has to quote it. Inconclusive episodes are not
    /// quoted (they never reach the ISP).
    fn from_episodes(eps: &[(usize, &Episode)], input: &SupportInput<'_>) -> Self {
        let mut out = Self::default();
        for (idx, ep) in eps.iter().filter(|(_, ep)| !ep.is_inconclusive()) {
            let stamp = fmt_stamp(ep.start, input.sessions[*idx].report.tz());
            match ep.cause {
                Some(Verdict::LineProblem) => out.line.push(stamp),
                Some(Verdict::UpstreamProblem) => out.upstream.push(stamp),
                _ => {}
            }
        }
        out
    }

    /// Whether some episode saw the ISP hop down: only then may the ask name the access line,
    /// because only then it has a time to quote.
    pub fn names_line(&self) -> bool {
        !self.line.is_empty()
    }

    /// The times the ISP ask quotes. When it names the access line (`names_line`), only the
    /// `line_problem` times, where the hop was seen down; otherwise the `upstream_problem` times,
    /// with the neutral "beyond the router" text (ADR 0009).
    pub fn quoted(&self, names_line: bool) -> Vec<String> {
        let all = if names_line { &self.line } else { &self.upstream };
        all.iter().take(MAX_QUOTED).cloned().collect()
    }
}

/// Rows for `eps` (episode and index of its session in `input.sessions`, newest first). The table
/// keeps the newest `MAX_ROWS`; the ISP time lists come from all of `eps`.
pub(super) fn build(eps: &[(usize, &Episode)], input: &SupportInput<'_>, redactor: &Redactor) -> IncidentRows {
    let mut out = IncidentRows {
        rows: Vec::new(),
        docsis_matched_notes: Vec::new(),
        isp_timestamps: IspStamps::from_episodes(eps, input),
        dns_timestamps: Vec::new(),
        router_timestamps: Vec::new(),
    };
    for (idx, ep) in eps.iter().take(MAX_ROWS) {
        let utc_s = fmt_utc(ep.start);
        let loc_s = fmt_local(ep.start, input.sessions[*idx].report.tz());
        let mut details: Vec<String> =
            ep.context_msg.iter().filter(|m| !is_lan_finding_code(&m.code)).map(|m| redactor.text(&m.text)).collect();
        for rl in input.router_log {
            if router_log_near(rl.ts, ep.start, ep.end) {
                let txt = format!("DOCSIS {}: {}", rl.priority, redactor.text(&rl.text));
                out.docsis_matched_notes.push(format!("{utc_s} ({txt})"));
                details.push(txt);
            }
        }
        let inconclusive = ep.is_inconclusive();
        let stamp = fmt_stamp(ep.start, input.sessions[*idx].report.tz());
        match ep.cause.filter(|_| !inconclusive) {
            Some(Verdict::RouterProblem) => out.router_timestamps.push(stamp),
            Some(Verdict::Dns) => out.dns_timestamps.push(stamp),
            _ => {}
        }
        out.rows.push(SupportIncidentRow {
            start_utc: utc_s,
            start_local: loc_s,
            duration_s: ep.duration_s,
            iface: ep.iface.clone(),
            state: ep.state.as_str().into(),
            cause: ep.cause.map_or("unknown", Verdict::as_str).into(),
            detail: details.into_iter().take(3).collect::<Vec<_>>().join("; "),
            inconclusive,
        });
    }
    out
}

/// The ISP ask. It names the access line only when it has a line time to quote. `counts` are the
/// incidents beyond the router and the line incidents among them: the incident count can be more
/// than the episodes that saw the ISP hop down, or less (a mixed incident).
pub(super) fn isp_line_ask(lang: SupportLang, stamps: &IspStamps, counts: [u32; 2], has_docsis: bool) -> SupportAsk {
    let [isp_n, line_incidents] = counts;
    let names_line = stamps.names_line();
    let line_n = if names_line { line_incidents.max(1) } else { 0 };
    SupportAsk {
        code: "isp_check_access_line".into(),
        severity: AskSeverity::High,
        target: SupportAudience::Isp,
        summary: i18n::ask_isp_line_sum(lang, names_line).into(),
        rationale: i18n::ask_isp_line_rat(lang, isp_n, line_n, has_docsis),
        evidence_timestamps: stamps.quoted(names_line),
    }
}

pub(super) fn fmt_utc(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// A time in the UTC offset of the session (`Report::tz`), never in the one of the host that
/// builds the pack: the same session gives the same pack on every host. The date is shown when
/// it is not the UTC date (a time near midnight), so the reader does not take the wrong day.
fn fmt_local(t: DateTime<Utc>, tz: FixedOffset) -> String {
    let local = t.with_timezone(&tz);
    if local.date_naive() == t.date_naive() {
        local.format("%H:%M:%S %:z").to_string()
    } else {
        local.format("%Y-%m-%d %H:%M:%S %:z").to_string()
    }
}

/// `UTC time / session time`: how the asks quote the time of an episode.
pub(super) fn fmt_stamp(t: DateTime<Utc>, tz: FixedOffset) -> String {
    format!("{} / {}", fmt_utc(t), fmt_local(t, tz))
}

/// Incidents of `r` whose layer verdict is `v`.
pub(super) fn incidents_of(r: &Report, v: Verdict) -> u32 {
    r.incidents.get(v.as_str()).copied().unwrap_or(0)
}

/// Incidents beyond the router: the access line, the internet beyond the ISP hop, and failures
/// upstream of the router with the ISP hop unseen (line or internet, ADR 0009).
pub(super) fn beyond_router_incidents(r: &Report) -> u32 {
    Verdict::ALL.into_iter().filter(|v| v.is_beyond_router()).map(|v| incidents_of(r, v)).sum()
}

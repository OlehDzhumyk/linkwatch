//! The incident table of the support pack: one row per episode, with its time in UTC and in the
//! UTC offset of the session that recorded it, and the time lists that the asks quote.

use super::{SupportAudience, SupportIncidentRow, SupportInput, SupportLang, findings::is_lan_finding_code, i18n, redact::Redactor};
use crate::analyze::{Episode, Report, router_log_near};
use crate::model::Verdict;
use chrono::{DateTime, FixedOffset, Utc};
use lw_core::pack_rules::{AskTimes, RowOrder};

/// Rows of the incident table are limited to this many. A longer log keeps the longest episodes
/// (equal duration: the newest), so an old outage is not pushed out by newer micro-drops; for
/// the provider, network-caused episodes are kept before inconclusive ones (`pack_rules::RowOrder`). The
/// rows that stay are listed newest first. Every format says how many of how many it shows.
const MAX_ROWS: usize = 50;
/// An ask quotes at most this many times, newest first.
const MAX_QUOTED: usize = 5;

/// The table and the evidence lists built from the same episodes.
pub(super) struct IncidentRows {
    pub rows: Vec<SupportIncidentRow>,
    /// How many episodes there are: the table can hold fewer (`MAX_ROWS`).
    pub total: u32,
    pub docsis_matched_notes: Vec<String>,
    pub stamps: AskStamps,
}

/// The times that the asks may quote, formatted (`fmt_stamp`), newest first.
pub(super) type AskStamps = AskTimes<String>;

/// The times of all `eps`, not only of the rows of the table (`AskTimes::from_episodes`).
fn ask_stamps(eps: &[(usize, &Episode)], input: &SupportInput<'_>) -> AskStamps {
    AskTimes::from_episodes(eps.iter().map(|(idx, ep)| (*ep, fmt_stamp(ep.start, input.sessions[*idx].report.tz()))))
}

/// The first `MAX_QUOTED` of `newest_first`: the times an ask shows.
pub(super) fn first_quoted(newest_first: &[String]) -> Vec<String> {
    newest_first.iter().take(MAX_QUOTED).cloned().collect()
}

/// Rows for `eps` (episode and index of its session in `input.sessions`, newest first). The table
/// keeps `MAX_ROWS` in the order of `audience`; the time lists of the asks come from all of `eps`.
pub(super) fn build(
    eps: &[(usize, &Episode)],
    input: &SupportInput<'_>,
    redactor: &Redactor,
    lang: SupportLang,
    audience: SupportAudience,
) -> IncidentRows {
    let mut out = IncidentRows {
        rows: Vec::new(),
        total: u32::try_from(eps.len()).unwrap_or(u32::MAX),
        docsis_matched_notes: Vec::new(),
        stamps: ask_stamps(eps, input),
    };
    for (_, ep) in eps {
        let utc_s = fmt_utc(ep.start);
        out.docsis_matched_notes.extend(docsis_notes(ep, input, redactor).map(|n| format!("{utc_s} ({n})")));
    }
    let kept = RowOrder::of(audience.into()).keep(eps, MAX_ROWS, |(_, ep)| (ep.is_inconclusive(), ep.duration_s));
    out.rows = kept.into_iter().map(|(idx, ep)| row(*idx, ep, input, redactor, lang)).collect();
    out
}

/// The router log lines near `ep`, redacted.
fn docsis_notes<'a>(ep: &'a Episode, input: &'a SupportInput<'_>, redactor: &'a Redactor) -> impl Iterator<Item = String> + 'a {
    input
        .router_log
        .iter()
        .filter(|rl| router_log_near(rl.ts, ep.start, ep.end))
        .map(|rl| format!("DOCSIS {}: {}", rl.priority, redactor.text(&rl.text)))
}

fn row(idx: usize, ep: &Episode, input: &SupportInput<'_>, redactor: &Redactor, lang: SupportLang) -> SupportIncidentRow {
    let mut details: Vec<String> =
        ep.context_msg.iter().filter(|m| !is_lan_finding_code(&m.code)).map(|m| redactor.text(&i18n::message(lang, m))).collect();
    details.extend(docsis_notes(ep, input, redactor));
    SupportIncidentRow {
        start_utc: fmt_utc(ep.start),
        start_local: fmt_local(ep.start, input.sessions[idx].report.tz()),
        duration_s: ep.duration_s,
        iface: ep.iface.clone(),
        state: ep.state.as_str().into(),
        cause: ep.cause.as_str().into(),
        detail: details.into_iter().take(3).collect::<Vec<_>>().join("; "),
        inconclusive: ep.is_inconclusive(),
    }
}

/// The summary, the rationale and the times of the ISP ask. It names the access line only when it
/// has a line time to quote. `counts` are the incidents beyond the router and the line incidents
/// among them: the incident count can be more than the episodes that saw the ISP hop down, or less
/// (a mixed incident).
pub(super) fn isp_line_words(lang: SupportLang, stamps: &AskStamps, counts: [u32; 2], has_docsis: bool) -> (String, String, Vec<String>) {
    let [isp_n, line_incidents] = counts;
    let names_line = stamps.names_line();
    let line_n = if names_line { line_incidents.max(1) } else { 0 };
    (
        i18n::ask_isp_line_sum(lang, names_line).into(),
        i18n::ask_isp_line_rat(lang, isp_n, line_n, has_docsis, stamps.paths),
        first_quoted(stamps.isp()),
    )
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

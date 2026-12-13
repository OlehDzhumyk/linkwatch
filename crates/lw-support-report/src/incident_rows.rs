//! The incident table of the support pack: one row per episode, with its time in UTC and in the
//! UTC offset of the session that recorded it, and the time lists that the asks quote.

use super::evidence::IncidentSpan;
use super::{Audience, SupportIncidentRow, SupportInput, SupportLang, findings::is_lan_finding_code, i18n, redact::Redactor};
use crate::analyze::{Episode, router_log_near};
use crate::model::iface_alias;
use chrono::{DateTime, FixedOffset, Utc};
use lw_core::pack_rules::{AskEvidence, AskTimes, RowOrder, counted_episodes};

/// Rows of the incident table are limited to this many. A longer log keeps the longest episodes
/// (equal duration: the newest), so an old outage is not pushed out by newer micro-drops; for
/// the provider, network-caused episodes are kept before inconclusive ones (`pack_rules::RowOrder`). The
/// rows that stay are listed newest first. Every format says how many of how many it shows.
const MAX_ROWS: usize = 50;
/// A row shows at most this many evidence details (context messages, then DOCSIS notes), so the
/// table stays readable; the one-path caveat comes on top of them.
const MAX_DETAILS: usize = 3;
/// An ask quotes at most this many times, newest first.
const MAX_QUOTED: usize = 5;

/// The table and the evidence lists built from the same episodes.
pub(super) struct IncidentRows {
    pub rows: Vec<SupportIncidentRow>,
    /// The time and path of each row (the bundles of the pack, ADR 0018 D6).
    pub spans: Vec<IncidentSpan>,
    /// How many episodes there are: the table can hold fewer (`MAX_ROWS`).
    pub total: u32,
    pub docsis_matched_notes: Vec<String>,
    pub stamps: AskStamps,
}

/// The evidence that the asks may quote, formatted (`fmt_stamp`), newest first.
pub(super) type AskStamps = AskTimes<String>;

/// The evidence of the asks from every counted episode of every session, not only of the rows of
/// the table (`AskTimes::from_sessions`); none of a polluted point (`counted_episodes`, task 0412).
fn ask_stamps(input: &SupportInput<'_>) -> AskStamps {
    let sessions = counted_episodes(input.sessions);
    AskTimes::from_sessions(sessions, |idx, ep| fmt_stamp(ep.start, input.sessions[idx].report.tz()))
}

/// The first `MAX_QUOTED` of `newest_first`: the times an ask shows.
pub(super) fn first_quoted(newest_first: &[String]) -> Vec<String> {
    newest_first.iter().take(MAX_QUOTED).cloned().collect()
}

/// The times an ask shows of its evidence: the first `MAX_QUOTED`; none without evidence.
pub(super) fn quoted(evidence: Option<&AskEvidence<String>>) -> Vec<String> {
    evidence.map(|e| e.shown(MAX_QUOTED).cloned().collect()).unwrap_or_default()
}

/// Rows for `eps` (episode and index of its session in `input.sessions`, newest first). The table
/// keeps `MAX_ROWS` in the order of `audience`; the evidence of the asks comes from every episode
/// of every session.
pub(super) fn build(
    eps: &[(usize, &Episode)],
    input: &SupportInput<'_>,
    redactor: &Redactor,
    lang: SupportLang,
    audience: Audience,
) -> IncidentRows {
    let mut out = IncidentRows {
        rows: Vec::new(),
        spans: Vec::new(),
        total: u32::try_from(eps.len()).unwrap_or(u32::MAX),
        docsis_matched_notes: Vec::new(),
        stamps: ask_stamps(input),
    };
    for (_, ep) in eps {
        let utc_s = fmt_utc(ep.start);
        out.docsis_matched_notes.extend(docsis_notes(ep, input, redactor).map(|n| format!("{utc_s} ({n})")));
    }
    let kept = RowOrder::of(audience).keep(eps, MAX_ROWS, |(_, ep)| (ep.is_inconclusive(), ep.duration_s));
    out.spans = kept.iter().map(|(_, ep)| IncidentSpan { start: ep.start, end: ep.end, iface: ep.iface.clone() }).collect();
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
    // A layer that one path named alone: the router itself is not excluded (ADR 0010), first and
    // outside the `MAX_DETAILS` of evidence, so it never pushes out a message or a DOCSIS note.
    // The Markdown report row says the same.
    let caveat = ep.is_one_path_layer().then(|| i18n::router_not_excluded(lang).to_string());
    let msgs = ep.context_msg.iter().filter(|m| !is_lan_finding_code(&m.code)).map(|m| redactor.text(&i18n::message(lang, m)));
    let evidence = msgs.chain(docsis_notes(ep, input, redactor)).take(MAX_DETAILS);
    SupportIncidentRow {
        start_utc: fmt_utc(ep.start),
        start_local: fmt_local(ep.start, input.sessions[idx].report.tz()),
        duration_s: ep.duration_s,
        // A name made from a MAC leaves the host as its kind (ADR 0018 D5, task 0490); the span
        // keeps the stored name to join the bundle index.
        iface: iface_alias(&ep.iface).into_owned(),
        state: ep.state.as_str().into(),
        cause: ep.cause.as_str().into(),
        detail: caveat.into_iter().chain(evidence).collect::<Vec<_>>().join("; "),
        inconclusive: ep.is_inconclusive(),
    }
}

/// The summary, the rationale and the times of the ISP ask. It names the access line only when it
/// has line evidence, and then quotes only those times. The rationale counts every incident
/// beyond the router (line and upstream) and says how many of them the line times are.
pub(super) fn isp_line_words(lang: SupportLang, stamps: &AskStamps, has_docsis: bool) -> (String, String, Vec<String>) {
    let line_n = stamps.line().map_or(0, AskEvidence::incidents);
    let times = quoted(stamps.isp());
    let mut rationale = i18n::ask_isp_line_rat(lang, stamps.isp_incidents(), line_n, has_docsis, stamps.paths);
    // The line times are the quoted ones only when the rationale says "only the line outages".
    if let Some(line) = stamps.line().filter(|_| line_n > 0 && line_n < stamps.isp_incidents()) {
        rationale.extend(i18n::ask_times_cut(lang, times.len(), line.shown(usize::MAX).count()));
    }
    (i18n::ask_isp_line_sum(lang, stamps.line().is_some()).into(), rationale, times)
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

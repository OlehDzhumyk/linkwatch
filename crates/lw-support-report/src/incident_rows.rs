//! The incident table of the support pack: one row per episode, with its time in UTC and in the
//! UTC offset of the session that recorded it, and the time lists that the asks quote.

use super::evidence::IncidentSpan;
use super::{Audience, SupportIncidentRow, SupportInput, SupportLang, findings::is_lan_finding_code, i18n, redact::Redactor};
use crate::analyze::{Episode, router_log_near};
use crate::model::{Msg, iface_alias};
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

/// The times that an ask lists (the newest `MAX_QUOTED`) and how many its evidence has. When the
/// list is cut, the ask says so (`i18n::ask_times_cut`), whichever ask it is.
#[derive(Default)]
pub(super) struct QuotedTimes {
    pub times: Vec<String>,
    pub total: usize,
}

impl QuotedTimes {
    pub(super) fn first(newest_first: &[String]) -> Self {
        Self { times: newest_first.iter().take(MAX_QUOTED).cloned().collect(), total: newest_first.len() }
    }

    /// Of the evidence of an ask; none without evidence.
    pub(super) fn of(evidence: Option<&AskEvidence<String>>) -> Self {
        evidence.map_or_else(Self::default, |e| Self { times: e.shown(MAX_QUOTED).cloned().collect(), total: e.shown(usize::MAX).count() })
    }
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
        .map(|rl| format!("DOCSIS {}: {}", rl.priority, redactor.free_text(&rl.text)))
}

/// A context message for the reader. Only the router log line quotes another device; every other
/// message, a host alert too, has only words of linkwatch.
fn context_text(m: &Msg, redactor: &Redactor, lang: SupportLang) -> String {
    let text = i18n::message(lang, m);
    match m.args.get("line") {
        Some(line) if m.code == "c_router_log" => redactor.quoting(&text, line),
        None if m.code == "c_router_log" => redactor.free_text(&text),
        _ => redactor.text(&text),
    }
}

fn row(idx: usize, ep: &Episode, input: &SupportInput<'_>, redactor: &Redactor, lang: SupportLang) -> SupportIncidentRow {
    // A layer that one path named alone: the router itself is not excluded (ADR 0010), first and
    // outside the `MAX_DETAILS` of evidence, so it never pushes out a message or a DOCSIS note.
    // The Markdown report row says the same.
    let caveat = ep.is_one_path_layer().then(|| i18n::router_not_excluded(lang).to_string());
    let msgs = ep.context_msg.iter().filter(|m| !is_lan_finding_code(&m.code)).map(|m| context_text(m, redactor, lang));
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
pub(super) fn isp_line_words(lang: SupportLang, stamps: &AskStamps, has_docsis: bool) -> (String, String, QuotedTimes) {
    let line_n = stamps.line().map_or(0, AskEvidence::incidents);
    let rationale = i18n::ask_isp_line_rat(lang, stamps.isp_incidents(), line_n, has_docsis, stamps.paths);
    (i18n::ask_isp_line_sum(lang, stamps.line().is_some()).into(), rationale, QuotedTimes::of(stamps.isp()))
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

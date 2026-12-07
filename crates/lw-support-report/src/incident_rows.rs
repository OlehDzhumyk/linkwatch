//! The incident table of the support pack: one row per episode, with its time in UTC and in the
//! UTC offset of the session that recorded it, and the time lists that the asks quote.

use super::{
    AskSeverity, SupportAsk, SupportAudience, SupportIncidentRow, SupportInput, SupportLang, findings::is_lan_finding_code, i18n,
    redact::Redactor,
};
use crate::analyze::{Episode, Report, router_log_near};
use crate::model::Verdict;
use chrono::{DateTime, FixedOffset, Utc};

/// Rows of the incident table are limited to this many. A longer log keeps the longest episodes
/// (equal duration: the newest), so an old outage is not pushed out by newer micro-drops; for
/// the provider, network-caused episodes are kept before inconclusive ones (`RowOrder`). The
/// rows that stay are listed newest first. Every format says how many of how many it shows.
const MAX_ROWS: usize = 50;
/// An ask quotes at most this many times, newest first.
const MAX_QUOTED: usize = 5;

/// Which rows a list keeps when it cannot hold all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowOrder {
    /// The longest (equal duration: the newest).
    Longest,
    /// The network-caused ones before the inconclusive ones, then the longest.
    NetworkFirst,
}

impl RowOrder {
    /// The first times a provider reads must be confirmed ones: inconclusive episodes are often
    /// long and would fill the list.
    pub fn of(audience: SupportAudience) -> Self {
        if audience == SupportAudience::Isp { Self::NetworkFirst } else { Self::Longest }
    }

    /// The `n` of `newest_first` that this order keeps, still newest first. `key` gives
    /// whether an item is inconclusive, and its duration in seconds.
    pub fn keep<T>(self, newest_first: &[T], n: usize, key: impl Fn(&T) -> (bool, f64)) -> Vec<&T> {
        let rank = |item: &T| {
            let (inconclusive, duration_s) = key(item);
            (inconclusive && self == Self::NetworkFirst, duration_s)
        };
        let mut picked: Vec<(usize, &T)> = newest_first.iter().enumerate().collect();
        picked.sort_by(|a, b| {
            let (a, b) = (rank(a.1), rank(b.1));
            a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)) // stable: newer stays ahead
        });
        picked.truncate(n);
        picked.sort_by_key(|(i, _)| *i);
        picked.into_iter().map(|(_, item)| item).collect()
    }
}

/// The table and the evidence lists built from the same episodes.
pub(super) struct IncidentRows {
    pub rows: Vec<SupportIncidentRow>,
    /// How many episodes there are: the table can hold fewer (`MAX_ROWS`).
    pub total: u32,
    pub docsis_matched_notes: Vec<String>,
    pub stamps: AskStamps,
}

/// Times of the episodes that the ISP, router and DNS asks can quote, newest first.
/// `internet_problem` episodes are not here: the ISP hop answered, so the ISP ask has nothing to
/// send to the access line.
pub(super) struct AskStamps {
    line: Vec<String>,
    upstream: Vec<String>,
    router: Vec<String>,
    dns: Vec<String>,
    /// Which paths saw the outages beyond the router.
    paths: i18n::OutagePaths,
}

impl AskStamps {
    /// The times of all `eps`, not only of the rows of the table: an episode that is not a row
    /// still has to be quoted. Inconclusive episodes are not quoted (they never reach an ask).
    fn from_episodes(eps: &[(usize, &Episode)], input: &SupportInput<'_>) -> Self {
        let quoted: Vec<&(usize, &Episode)> = eps.iter().filter(|(_, ep)| !ep.is_inconclusive()).collect();
        let paths = outage_paths(quoted.iter().map(|(_, ep)| *ep));
        let mut out = Self { line: vec![], upstream: vec![], router: vec![], dns: vec![], paths };
        for (idx, ep) in quoted {
            let list = match ep.cause {
                Verdict::LineProblem => &mut out.line,
                Verdict::UpstreamProblem => &mut out.upstream,
                Verdict::RouterProblem => &mut out.router,
                Verdict::Dns => &mut out.dns,
                _ => continue,
            };
            list.push(fmt_stamp(ep.start, input.sessions[*idx].report.tz()));
        }
        out
    }

    /// The times the router ask quotes.
    pub fn router(&self) -> Vec<String> {
        first_quoted(&self.router)
    }

    /// The times the DNS ask quotes.
    pub fn dns(&self) -> Vec<String> {
        first_quoted(&self.dns)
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
        first_quoted(if names_line { &self.line } else { &self.upstream })
    }
}

/// Which paths saw the quoted outages beyond the router. "On the one monitored path" is true only
/// when each of them came from one path alone, "every path" only when none did.
fn outage_paths<'a>(quoted: impl Iterator<Item = &'a Episode>) -> i18n::OutagePaths {
    let (one, more): (Vec<_>, Vec<_>) = quoted.filter(|ep| ep.cause.is_beyond_router()).partition(|ep| ep.is_one_path_beyond_router());
    match (one.is_empty(), more.is_empty()) {
        (true, _) => i18n::OutagePaths::Every,
        (false, true) => i18n::OutagePaths::One,
        (false, false) => i18n::OutagePaths::Partly,
    }
}

fn first_quoted(newest_first: &[String]) -> Vec<String> {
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
        stamps: AskStamps::from_episodes(eps, input),
    };
    for (_, ep) in eps {
        let utc_s = fmt_utc(ep.start);
        out.docsis_matched_notes.extend(docsis_notes(ep, input, redactor).map(|n| format!("{utc_s} ({n})")));
    }
    let kept = RowOrder::of(audience).keep(eps, MAX_ROWS, |(_, ep)| (ep.is_inconclusive(), ep.duration_s));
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

/// The ISP ask. It names the access line only when it has a line time to quote. `counts` are the
/// incidents beyond the router and the line incidents among them: the incident count can be more
/// than the episodes that saw the ISP hop down, or less (a mixed incident).
pub(super) fn isp_line_ask(lang: SupportLang, stamps: &AskStamps, counts: [u32; 2], has_docsis: bool) -> SupportAsk {
    let [isp_n, line_incidents] = counts;
    let names_line = stamps.names_line();
    let line_n = if names_line { line_incidents.max(1) } else { 0 };
    SupportAsk {
        code: "isp_check_access_line".into(),
        severity: AskSeverity::High,
        target: SupportAudience::Isp,
        summary: i18n::ask_isp_line_sum(lang, names_line).into(),
        rationale: i18n::ask_isp_line_rat(lang, isp_n, line_n, has_docsis, stamps.paths),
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

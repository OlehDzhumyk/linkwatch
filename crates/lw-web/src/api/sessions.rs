//! Sessions tab: the session list, per-session summary and events, comparison and the
//! support report.

use super::guest_names::Reader;
use super::guest_view;
use super::guest_words;
use super::index::{index_sessions, report_numbers};
use super::report::resolve_report_target;
use super::{
    ApiError, ApiResult, LimitQuery, MAX_SCAN_LINES, attachment_response, blocking, blocking_build, build_permit, internal, json_body,
    safe_slug, session_dir, web_load_opts,
};
use crate::live::EVENTS_KEPT;
use crate::model::{Envelope, Record, Stream};
use crate::session::{self, evidence};
use crate::store::read;
use crate::support_report::{
    Audience, PackEvidence, RedactionLevel, SupportFormat, SupportInput, SupportLang, SupportOpts, SupportPack, build_pack, render_html,
    render_markdown,
};
use crate::{AppState, Role};
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use std::path::PathBuf;

/// Most sessions listed.
const MAX_SESSIONS: usize = 500;

/// `GET /api/sessions/{id}/events`: newest first.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct SessionEventsResponse {
    #[serde(serialize_with = "super::events_in_full")]
    pub events: Vec<Envelope>,
    /// Lines that could not be parsed.
    pub skipped_lines: u64,
    /// Lines of a newer session format: a newer linkwatch wrote them, and this version does not
    /// read them (docs/CONTRACTS.md, "Session format").
    pub newer_lines: u64,
    /// Older lines that were left out because the session has more than `MAX_SCAN_LINES` event
    /// lines (the newest are kept). 0 when nothing was cut.
    pub cut_lines: u64,
}

/// `GET /api/sessions`: newest first. Sessions shorter than a minute are left out
/// (except the running one).
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct SessionsResponse {
    pub sessions: Vec<SessionEntry>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub(crate) struct SessionEntry {
    /// Directory name of the session.
    pub id: String,
    /// This is the running session.
    pub current: bool,
    pub started: DateTime<Utc>,
    pub last_seen: Option<DateTime<Utc>>,
    pub host: String,
    pub version: String,
    pub point: Option<String>,
    pub label: Option<String>,
    pub note: Option<String>,
    /// Last heartbeat minus start (up to now for the running session).
    pub duration_s: Option<f64>,
    /// The report's lowest measured path when the web has built the report (task 0261), else
    /// summary.json; `None` when no path was measured.
    pub availability_pct: Option<f64>,
    /// The measured share (whole percent, rounded down) of the path that `availability_pct`
    /// names, from the same source (the report, else summary.json), only when that path did not
    /// measure at least `COVERAGE_NOTE_MIN_S` (task 0470): the list shows it next to the
    /// availability. Absent otherwise, and for a summary.json written before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub measured_pct: Option<u64>,
    pub verdict: Option<String>,
    pub drops_per_h: Option<f64>,
    /// summary.json as written at the end of the session (free-form).
    pub summary: Option<Value>,
}

/// Sessions (newest first) with meta, duration and summary; tiny ones left out. A reader that is
/// not the owner gets the rows of `guest_view::strip_session_entry` (task 0491).
pub(super) async fn sessions(State(st): State<AppState>, Extension(role): Extension<Role>) -> ApiResult {
    let data_dir = st.data_dir.clone();
    let cache = st.index.clone();
    let current = st.live.read(|s| s.session.as_ref().map(|m| m.session.clone()));
    let reader = Reader::of(&st, role).await;
    blocking(&st, move || {
        let now = Utc::now();
        let cur = current.as_deref();
        let sessions = index_sessions(&data_dir, &cache);
        let reports = report_numbers(&data_dir, &cache);
        let mut list: Vec<SessionEntry> = sessions
            .iter()
            .rev()
            .filter(|s| !s.tiny(cur, now))
            .take(MAX_SESSIONS)
            .map(|s| {
                let duration_s = s.duration_s(cur, now);
                let numbers = reports.get(&s.id).copied().unwrap_or_else(|| s.listed_numbers());
                SessionEntry {
                    id: s.id.clone(),
                    current: cur == Some(s.id.as_str()),
                    started: s.started,
                    last_seen: s.last_seen,
                    host: s.host.clone(),
                    version: s.version.clone(),
                    point: s.point.clone(),
                    label: s.label.clone(),
                    note: s.note.clone(),
                    duration_s,
                    availability_pct: numbers.pct,
                    measured_pct: numbers.measured_pct,
                    verdict: s.verdict(),
                    drops_per_h: s.drops().zip(s.recorded_s()).filter(|(_, d)| *d > 0.0).map(|(n, d)| n as f64 / (d / 3600.0)),
                    summary: s.summary.clone(),
                }
            })
            .collect();
        // Here, not on the async thread: the copies of 500 sessions with their summaries take time.
        if let Some(names) = reader.names() {
            list.iter_mut().for_each(|e| guest_view::strip_session_entry(e, names));
        }
        json_body(&SessionsResponse { sessions: list })
    })
    .await
}

/// summary.json of a session. It holds the ISP hop, the point and the label: a reader that is not the
/// owner gets the copy of `guest_view::strip_summary` (tasks 0491, 0840).
pub(super) async fn session_summary(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    UrlPath(id): UrlPath<String>,
) -> ApiResult {
    let reader = Reader::of(&st, role).await;
    let dir = session_dir(&st, &reader, &id)?;
    let s = blocking(&st, move || {
        let mut s = read::summary(&dir);
        if let Some(names) = reader.names() {
            s.iter_mut().for_each(|v| guest_view::strip_summary(v, names));
        }
        s
    })
    .await?;
    s.map(|v| Json(v).into_response()).ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("session {id} has no summary yet")))
}

/// The last `limit` events of a session, newest first (heartbeats excluded), from the newest
/// `max_lines` lines of its event stream. Also the number of lines that could not be parsed, of
/// lines of a newer format, and of older lines that were left out. The gap of a restart is the
/// one the report uses (`session::cut_start_gaps`), not the stored one.
pub(super) fn recent_events(dir: &std::path::Path, limit: usize, max_lines: usize) -> SessionEventsResponse {
    let mut ring: VecDeque<Envelope> = VecDeque::with_capacity(limit);
    let mut lines = session::Capped::open(dir, Stream::Events, Some(max_lines), None);
    for env in lines.by_ref() {
        if matches!(env.rec, Record::Event(_)) {
            if ring.len() == limit {
                ring.pop_front();
            }
            ring.push_back(env);
        }
    }
    let mut events: Vec<Envelope> = ring.into_iter().rev().collect();
    session::cut_start_gaps(dir, &mut events, Some(max_lines));
    SessionEventsResponse { events, skipped_lines: lines.skipped(), newer_lines: lines.newer(), cut_lines: lines.dropped() as u64 }
}

/// Last `limit` events of a session, newest first (heartbeats excluded).
/// A reader that is not the owner gets `path_trace` events without hop addresses (task 0483 f1).
pub(super) async fn session_events(
    State(st): State<AppState>,
    axum::Extension(role): axum::Extension<crate::Role>,
    UrlPath(id): UrlPath<String>,
    Query(q): Query<LimitQuery>,
) -> ApiResult {
    let reader = Reader::of(&st, role).await;
    let dir = session_dir(&st, &reader, &id)?;
    let limit = q.limit.unwrap_or(200).clamp(1, EVENTS_KEPT);
    blocking(&st, move || {
        let mut events = recent_events(&dir, limit, MAX_SCAN_LINES);
        for e in &mut events.events {
            if let std::borrow::Cow::Owned(seen) = super::guest_view::for_role(e, &reader) {
                *e = seen;
            }
        }
        super::guest_view::aliased_json_for(&events, &reader)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct CompareQuery {
    sessions: String,
    tolerance_s: Option<f64>,
    format: Option<String>,
}

/// Most sessions in one comparison or support pack.
const MAX_PACK_SESSIONS: usize = 8;

/// The folders and the ids (as `reader` reads them) of a comma-separated list. A repeated id is an error.
fn session_dirs(st: &AppState, reader: &Reader, raw: &str) -> Result<(Vec<PathBuf>, Vec<String>), ApiError> {
    let (mut dirs, mut seen) = (Vec::new(), Vec::new());
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if seen.iter().any(|s| s == part) {
            return Err(ApiError(StatusCode::BAD_REQUEST, format!("duplicate session id {part}")));
        }
        dirs.push(session_dir(st, reader, part)?);
        seen.push(part.to_string());
    }
    Ok((dirs, seen))
}

/// Loads the sessions one after the other. The analyzer of a session is freed before the next
/// session is read, so only the results stay in memory: a request for 8 sessions holds 8 results
/// and one analyzer, never more. Callers hold the build permit ([`build_permit`]), so no second
/// request does the same at the same time. A guest gets the copies of `guest_view::strip_session`.
fn load_sessions(dirs: &[PathBuf], reader: &Reader) -> anyhow::Result<Vec<session::SessionResult>> {
    let mut results = Vec::with_capacity(dirs.len());
    for d in dirs {
        let mut s = session::load(d, &web_load_opts())?;
        if let Some(names) = reader.names() {
            guest_view::strip_session(&mut s, names);
        }
        results.push(s);
    }
    Ok(results)
}

/// The tolerance of a request for several sessions, in seconds.
fn tolerance(q: Option<f64>) -> Result<f64, ApiError> {
    let tol = q.unwrap_or(2.0);
    if !tol.is_finite() || !(0.0..=60.0).contains(&tol) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "tolerance_s must be 0..=60".into()));
    }
    Ok(tol)
}

/// The comparison of 2..=8 sessions. A reader that is not the owner gets it from the copies of
/// `guest_view::strip_session`, with the form rule on the result (gateway MACs, BSSIDs, ISP hops of
/// the network match); the match kind stays (task 0491).
pub(super) async fn compare_sessions(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Query(q): Query<CompareQuery>,
) -> ApiResult {
    let fmt = q.format.as_deref().unwrap_or("json");
    if !matches!(fmt, "json" | "md") {
        return Err(ApiError(StatusCode::BAD_REQUEST, "format must be json or md".into()));
    }
    let markdown = fmt == "md";
    let tol = tolerance(q.tolerance_s)?;
    let reader = Reader::of(&st, role).await;
    let (dirs, _) = session_dirs(&st, &reader, &q.sessions)?;
    if !(2..=MAX_PACK_SESSIONS).contains(&dirs.len()) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "sessions must list 2..=8 session ids".into()));
    }
    let site = st.site.clone();
    let build = build_permit(&st).await?;
    blocking_build(&st, build, move || {
        let views = load_sessions(&dirs, &reader)?;
        let mut rep = crate::compare::compare(views, &crate::compare::CompareOpts { tolerance_s: tol });
        if let Some(site) = site.as_deref() {
            site.attach_rf(&mut rep);
        }
        if let Some(names) = reader.names() {
            guest_view::strip_compare(&mut rep, names);
        }
        if markdown {
            let md = guest_view::text_for(crate::compare::to_markdown(&rep), &reader);
            return Ok(attachment_response("text/markdown; charset=utf-8", "linkwatch-compare.md", md.into_bytes()));
        }
        Ok::<_, anyhow::Error>(guest_view::json_for(&rep, &reader))
    })
    .await?
    .map_err(internal)
}

#[derive(Deserialize)]
pub(super) struct SupportReportQuery {
    sessions: Option<String>,
    audience: Option<String>,
    lang: Option<String>,
    redact: Option<String>,
    format: Option<String>,
    tolerance_s: Option<f64>,
    /// `1`: the evidence time line also lists samples and events (`--evidence`, task 0427 part b).
    evidence: Option<String>,
}

/// The options of a support pack request, checked.
struct PackRequest {
    opts: SupportOpts,
    format: SupportFormat,
}

fn bad_request<T>(msg: &str) -> Result<T, ApiError> {
    Err(ApiError(StatusCode::BAD_REQUEST, msg.into()))
}

fn pack_request(q: &SupportReportQuery) -> Result<PackRequest, ApiError> {
    let audience = match q.audience.as_deref().unwrap_or("isp") {
        "isp" => Audience::Isp,
        "landlord" => Audience::Landlord,
        "admin" => Audience::Admin,
        _ => return bad_request("audience must be isp, landlord, or admin"),
    };
    let lang = match q.lang.as_deref().unwrap_or("en") {
        "en" => SupportLang::En,
        "uk" => SupportLang::Uk,
        _ => return bad_request("lang must be en or uk"),
    };
    let redaction = match q.redact.as_deref() {
        // No choice: the pack takes the level of its reader (`SupportOpts::level`).
        None => None,
        Some("standard") => Some(RedactionLevel::Standard),
        Some("strict") => Some(RedactionLevel::Strict),
        Some("none") => Some(RedactionLevel::None),
        _ => return bad_request("redact must be standard, strict, or none"),
    };
    let format = match q.format.as_deref().unwrap_or("json") {
        "json" => SupportFormat::Json,
        "text" => SupportFormat::Text,
        "md" => SupportFormat::Md,
        "html" => SupportFormat::Html,
        _ => return bad_request("format must be json, text, md, or html"),
    };
    let lines = match q.evidence.as_deref().unwrap_or("0") {
        "0" | "false" => false,
        "1" | "true" => true,
        _ => return bad_request("evidence must be 0 or 1"),
    };
    let evidence = PackEvidence { lines, views: Vec::new() };
    Ok(PackRequest { opts: SupportOpts { audience, lang, redaction, tolerance_s: tolerance(q.tolerance_s)?, evidence }, format })
}

/// Puts the bundles of the listed incidents in `pack`, from the one loader (ADR 0018 D6 rule 1):
/// only these bundle files are opened. An `admin` pack of an `Owner` request then marks them as
/// read (rule 2); a guest marks nothing. A mark that fails is a log line, never a failed pack.
fn add_pack_evidence(pack: &mut SupportPack, dirs: &[PathBuf], lines: bool, owner: bool) {
    let views = evidence::PackViews::load(dirs, |e| pack.lists(e));
    pack.add_evidence(&PackEvidence { lines, views: views.views() });
    if owner && pack.audience == Audience::Admin {
        for note in views.mark_read(true) {
            tracing::warn!("{note}");
        }
    }
}

/// The name of several sessions in a download name.
const MANY: &str = "multi";

/// The part of a download name that tells which session it is: `source` is the session id or
/// [`MANY`]. The file goes to the reader with its name, and the id holds the name of the point, so
/// a strict pack has only the time stamp of the id; `session` for a directory that a person named.
fn file_slug(pack: &SupportPack, source: &str) -> String {
    let named = match pack.redaction {
        RedactionLevel::Strict if source != MANY => guest_words::stamp_at(source).unwrap_or_default(),
        _ => source,
    };
    safe_slug(named, "session")
}

/// The pack in the format of the request. A reader that is not the owner gets the form rule on the
/// whole text (task 0491); the names of places went before the pack was built (task 0840).
fn pack_response(pack: &SupportPack, format: SupportFormat, source: &str, reader: &Reader) -> Response {
    let slug = file_slug(pack, source);
    let text = |t: String| guest_view::text_for(t, reader);
    match format {
        SupportFormat::Json => guest_view::json_for(pack, reader),
        SupportFormat::Text => {
            ([(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"))], text(pack.short_text.clone())).into_response()
        }
        SupportFormat::Md => attachment_response(
            "text/markdown; charset=utf-8",
            &format!("support-report-{slug}.md"),
            text(render_markdown(pack)).into_bytes(),
        ),
        SupportFormat::Html => {
            attachment_response("text/html; charset=utf-8", &format!("support-report-{slug}.html"), text(render_html(pack)).into_bytes())
        }
    }
}

pub(super) async fn support_report(
    State(st): State<AppState>,
    Extension(role): Extension<Role>,
    Query(q): Query<SupportReportQuery>,
) -> ApiResult {
    let PackRequest { opts: mut pack_opts, format } = pack_request(&q)?;
    guest_view::pack_opts(&mut pack_opts, role);
    let reader = Reader::of(&st, role).await;
    let (mut dirs, seen) = match q.sessions.as_deref() {
        Some(raw) => session_dirs(&st, &reader, raw)?,
        None => (Vec::new(), Vec::new()),
    };
    if dirs.len() > MAX_PACK_SESSIONS {
        return bad_request("sessions must list at most 8 session ids");
    }
    let slug_src = if dirs.is_empty() {
        let (id, opt_dir) = resolve_report_target(&st, &reader, None)?;
        let Some(dir) = opt_dir else {
            return Err(ApiError(StatusCode::NOT_FOUND, "session has no recorded data yet".into()));
        };
        dirs.push(dir);
        reader.session_id(&id).into_owned()
    } else if seen.len() == 1 {
        seen[0].clone()
    } else {
        MANY.to_string()
    };

    // Task 0491: the audit names the router and its gateway; a reader that is not the owner gets a
    // pack without it.
    let audit = if role.owner() { st.router_audit.lock().await.clone() } else { None };
    let site = st.site.clone();
    let build = build_permit(&st).await?;
    blocking_build(&st, build, move || {
        let owner = reader.owner();
        let views = load_sessions(&dirs, &reader)?;
        let input = SupportInput { sessions: &views, site: site.as_deref(), router_audit: audit.as_ref(), cve: None, router_log: &[] };
        let mut pack = build_pack(&input, &pack_opts);
        add_pack_evidence(&mut pack, &dirs, pack_opts.evidence.lines, owner);
        pack.add_session_marks(&dirs, &views, owner);
        Ok::<_, anyhow::Error>(pack_response(&pack, format, &slug_src, &reader))
    })
    .await?
    .map_err(internal)
}

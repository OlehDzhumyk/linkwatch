//! Report tab: the structured session report, its cache and the report export.

use super::canary_mark::CanaryMark;
use super::guest_names::Reader;
use super::guest_view::answer;
use super::index::ListedNumbers;
use super::report_cache::{CachedReport, Export, Monitor, RunningSession, all_stream_files_stamp};
use super::report_types::{ReportEpisode, ReportHour, ReportIface, ReportLan, ReportResponse, ReportRouter};
use super::{ApiError, ApiResult, blocking_build, build_permit, internal, safe_slug, session_dir, web_load_opts};
use crate::analyze::{Report, is_load_provoked};
use crate::session;
use crate::verdict;
use crate::verdict::text::Lang;
use crate::{AppState, Role};
use axum::Extension;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Deserialize)]
pub(super) struct ReportQuery {
    session: Option<String>,
}

/// The report sends the newest episodes only: a long session has hundreds, and the list is for
/// reading. `ReportResponse::episodes_total` gives the number of all.
const MAX_REPORT_EPISODES: usize = 100;

/// The report of a session that is not running: a full read of its files.
pub(super) fn analyze_session_raw(dir: &Path) -> anyhow::Result<Report> {
    Ok(session::load(dir, &web_load_opts())?.report)
}

/// The report of `dir`: incremental when it is the running session (`running` is its folder), else
/// a full read. Runs on a blocking thread: the running session is locked while it is read, which
/// takes seconds for a long session, so no async code may take that lock.
fn analyze_report(running_slot: &Arc<std::sync::Mutex<RunningSession>>, dir: &Path, running: Option<&Path>) -> anyhow::Result<Report> {
    let mut slot = running_slot.lock().unwrap_or_else(|e| e.into_inner());
    // Another session is current now: its analyzer is not needed any more.
    slot.keep_only(running);
    if running == Some(dir) {
        return slot.report(dir);
    }
    drop(slot);
    analyze_session_raw(dir)
}

fn report_ifaces(rep: &Report) -> Vec<ReportIface> {
    rep.ifaces
        .iter()
        .map(|i| ReportIface {
            iface: i.iface.clone(),
            role: i.role,
            ticks: i.ticks,
            availability_pct: i.availability_pct,
            episodes: i.episodes,
            micro_drops: i.micro_drops,
            down_s: i.down_s,
            longest_s: i.longest_s,
            gw_rtt_med: i.gw_rtt_med,
            net_rtt_med: i.net_rtt_med,
            loaded_gw_rtt_med: i.loaded_gw_rtt_med,
            loaded_net_rtt_med: i.loaded_net_rtt_med,
            peak_net_rtt_p95: i.peak_net_rtt_p95,
            signal_med: i.signal_med,
            busy_med: i.busy_med,
            retry_rate_per_min: i.retry_rate_per_min,
            stalls: i.stalls,
            roams: i.roams,
            speed_med_mbps: i.speed_med_mbps,
            coverage: i.coverage,
            coverage_note_pct: i.coverage.note_pct(),
            network_last_end: network_last_end(rep, &i.iface),
            hours: i
                .hours
                .iter()
                .map(|h| ReportHour {
                    hour: h.hour,
                    ticks: h.ticks,
                    loss_pct: h.loss_pct,
                    gw_rtt_med: h.gw_rtt_med,
                    net_rtt_med: h.net_rtt_med,
                    net_rtt_p95: h.net_rtt_p95,
                    episodes: h.episodes,
                    micro_drops: h.micro_drops,
                })
                .collect(),
        })
        .collect()
}

/// The end of the newest network-caused episode of `iface` in the whole report (review 0510 f1).
fn network_last_end(rep: &Report, iface: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    rep.episodes.iter().filter(|e| e.iface == iface && e.is_network_caused()).map(|e| e.end).max()
}

/// The newest episodes, newest first. `rep.episodes` is already in `Episode::time_order`
/// (`stages::episodes::finalize`), so the newest first is its reverse.
pub(super) fn report_episodes(rep: &Report) -> Vec<ReportEpisode> {
    rep.episodes
        .iter()
        .rev()
        .take(MAX_REPORT_EPISODES)
        .map(|ep| ReportEpisode {
            iface: ep.iface.clone(),
            role: ep.role,
            start: ep.start,
            end: ep.end,
            duration_s: ep.duration_s,
            state: ep.state,
            onset_state: ep.onset_state,
            cause: ep.cause,
            origin: ep.origin,
            band: ep.band.clone(),
            speedtest_active: ep.speedtest_active,
            context: ep.context_msg.clone(),
            finding: ep.finding.clone(),
            network_caused: ep.is_network_caused(),
            one_path_layer: ep.is_one_path_layer(),
            load_provoked: is_load_provoked(ep),
        })
        .collect()
}

/// The report as the UI gets it. `live_verdict` is what the running monitor says now, if anything.
pub(super) fn build_report(rep: Report, id: String, live_verdict: Monitor) -> CachedReport {
    let basis = verdict::basis(&rep);
    let canary = CanaryMark::of_session(&rep);
    let mut response = ReportResponse {
        session: id,
        from: rep.from,
        to: rep.to,
        hours: rep.hours,
        verdict: None,
        verdict_summary: String::new(),
        verdict_code: String::new(),
        verdict_args: Default::default(),
        network_incidents: rep.network_incidents,
        load_incidents: rep.load_incidents,
        observer_incidents: rep.observer_incidents,
        inconclusive_incidents: rep.inconclusive_incidents,
        ifaces: report_ifaces(&rep),
        episodes: report_episodes(&rep),
        episodes_total: rep.episodes.len(),
        network_episodes_total: rep.episodes.iter().filter(|e| e.is_network_caused()).count(),
        findings: rep.findings_msg,
        patterns: rep.patterns_msg,
        observer_findings: rep.observer_findings_msg,
        observer_trust: rep.observer_trust,
        canary,
        session_blinds: rep.session_blinds,
        router: rep.router.map(|r| ReportRouter {
            samples: r.samples,
            model: r.model,
            uptime_resets: r.uptime_resets,
            wan_down_samples: r.wan_down_samples,
            wan_rx_mbps_med: r.wan_rx_mbps_med,
            wan_rx_mbps_p95: r.wan_rx_mbps_p95,
        }),
        lan: rep.lan.map(|l| ReportLan {
            samples: l.samples,
            arp_alive_med: l.arp_alive_med,
            arp_alive_max: l.arp_alive_max,
            unique_seen_max: l.unique_seen_max,
        }),
        kept_from: rep.kept_from,
        marks: None,
    };
    response.set_headline(live_verdict.headline(&basis));
    CachedReport { response, basis }
}

/// The mark facts of the running session, kept between its builds (review 0428 r1 f2): a build
/// reads the newest events day and the windows of new marks only.
pub(super) fn running_marks() -> std::sync::MutexGuard<'static, session::evidence::marks::MarkCache> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<session::evidence::marks::MarkCache>> = std::sync::LazyLock::new(Default::default);
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// [`build_report`] with the marks of the session in `dir` (task 0428), without their notes.
/// `running`: the session that the monitor writes now (its facts are kept in [`running_marks`]).
fn build_with_marks(rep: Report, dir: &Path, id: String, live_verdict: Monitor, running: bool) -> CachedReport {
    let rows = if running { running_marks().rows(dir, &rep) } else { session::evidence::marks::mark_rows(dir, &rep) };
    let marks: Vec<_> = rows.into_iter().map(|m| m.without_note()).collect();
    let mut built = build_report(rep, id, live_verdict);
    built.response.marks = (!marks.is_empty()).then_some(marks);
    built
}

/// Whether `id` is the session that the monitor writes now, and where its folder is.
fn running_dir(st: &AppState) -> Option<(String, PathBuf)> {
    let id = st.live.read(|s| s.session.as_ref().map(|m| m.session.clone()))?;
    let dir = st.data_dir.join(&id);
    dir.join(crate::store::META_FILE).is_file().then_some((id, dir))
}

/// The stored id and the folder of `session` (an id as `reader` reads it), or of the running session.
pub(super) fn resolve_report_target(
    st: &AppState,
    reader: &Reader,
    session: Option<String>,
) -> Result<(String, Option<PathBuf>), ApiError> {
    match session {
        Some(id) => {
            let dir = session_dir(st, reader, &id)?;
            Ok((reader.stored_id(&id).unwrap_or_default().to_string(), Some(dir)))
        }
        None => {
            let cur_id = st.live.read(|s| s.session.as_ref().map(|m| m.session.clone()));
            Ok(match cur_id {
                Some(id) if st.data_dir.join(&id).join(crate::store::META_FILE).is_file() => (id.clone(), Some(st.data_dir.join(id))),
                Some(id) => (id, None),
                None => (String::new(), None),
            })
        }
    }
}

pub(super) async fn report(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<ReportQuery>) -> ApiResult {
    let reader = Reader::of(&st, role).await;
    let (built, live_verdict) = built_report(&st, &reader, q.session).await?;
    let of = reader.clone();
    Ok(answer(&reader, move || built.json(live_verdict, &of)).await)
}

/// The built report of `session` (the running one when `None`) and the live verdict to put on it. It
/// is as stored, for all readers: `reader` only gives the meaning of the id.
pub(super) async fn built_report(
    st: &AppState,
    reader: &Reader,
    session: Option<String>,
) -> Result<(Arc<CachedReport>, Monitor), ApiError> {
    let monitor_verdict = st.live.read(|s| Monitor { verdict: s.verdict });
    let (id, dir) = resolve_report_target(st, reader, session)?;
    let Some(dir) = dir else {
        // The running session before its first file, or no session at all.
        return Ok((Arc::new(build_report(Report::default(), id, monitor_verdict)), monitor_verdict));
    };
    // The running session is read incrementally; any other session is read whole and cached by file state.
    let running = running_dir(st).map(|(_, d)| d);
    let is_running = running.as_ref() == Some(&dir);
    // The verdict of the monitor says how the running session is now. It does not describe a session
    // that is over, so an old session gets the headline of its own data, as in the CLI.
    let live_verdict = if is_running { monitor_verdict } else { Monitor::default() };
    // No verdict in this key: a flapping live verdict must not defeat the rate limit.
    let fresh_key = dir.display().to_string();
    let hit = st.reports.lock().unwrap_or_else(|e| e.into_inner()).get_fresh(&fresh_key);
    if let Some(hit) = hit {
        return Ok((hit, live_verdict));
    }
    // One analysis at a time: viewers that arrive while it runs wait and then hit the cache.
    let build = build_permit(st).await?;
    let hit = st.reports.lock().unwrap_or_else(|e| e.into_inner()).get_fresh(&fresh_key);
    if let Some(hit) = hit {
        return Ok((hit, live_verdict));
    }
    let cache = st.reports.clone();
    let running_slot = st.running.clone();
    let index = st.index.clone();
    let rep = blocking_build(st, build, move || {
        if is_running {
            // The files change every few seconds: no file-state key, only the short reuse window.
            let rep = analyze_report(&running_slot, &dir, running.as_deref())?;
            let built = Arc::new(build_with_marks(rep, &dir, id, live_verdict, true));
            cache.lock().unwrap_or_else(|e| e.into_inner()).put_fresh(fresh_key, built.clone());
            return Ok::<_, anyhow::Error>(built);
        }
        let stamp = all_stream_files_stamp(&dir);
        let key = format!("{}|{stamp}", dir.display());
        let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
        let built = match c.get(&key) {
            Some(hit) => hit,
            None => {
                drop(c);
                let rep = analyze_report(&running_slot, &dir, running.as_deref())?;
                // The session list gives this number from now on (task 0261).
                index.lock().unwrap_or_else(|e| e.into_inner()).note_report(&id, stamp, ListedNumbers::of(&rep));
                let built = Arc::new(build_with_marks(rep, &dir, id, live_verdict, false));
                c = cache.lock().unwrap_or_else(|e| e.into_inner());
                c.put(key, built.clone());
                built
            }
        };
        c.put_fresh(fresh_key, built.clone());
        Ok::<_, anyhow::Error>(built)
    })
    .await?
    .map_err(internal)?;
    Ok((rep, live_verdict))
}

#[derive(Deserialize)]
pub(super) struct ExportQuery {
    session: Option<String>,
    format: Option<String>,
    /// The language of the "Marks" table of the Markdown: `en` (default) or `uk`.
    lang: Option<String>,
}

/// The Markdown of `rep` with its "Marks" table (design canary-mark-and-stats §1.3 rule 3), no note.
fn markdown_with_marks(rep: &Report, dir: &Path, running: bool, lang: Lang) -> String {
    let rows = if running { running_marks().rows(dir, rep) } else { session::evidence::marks::mark_rows(dir, rep) };
    let cells: Vec<_> = rows.iter().map(|r| r.cell()).collect();
    lw_core::report_marks::with_marks(rep, crate::analyze::to_markdown(rep), &cells, lang)
}

/// The export body of `rep`: JSON or the Markdown of `lang`. A reader that is not the owner
/// gets the copy of `guest_view::strip_report`, and the rules of `guest_view::json_for` on the text.
fn export_body(mut rep: Report, dir: &Path, running: bool, json: bool, lang: Lang, reader: &Reader) -> anyhow::Result<Vec<u8>> {
    if let Some(names) = reader.names() {
        super::guest_view::strip_report(&mut rep, names);
    }
    if let (true, Some(names)) = (json, reader.names()) {
        let mut v = serde_json::to_value(crate::analyze::with_headline(&rep))?;
        names.hide_value(&mut v);
        super::guest_view::scrub_value(&mut v);
        return Ok(serde_json::to_vec_pretty(&v)?);
    }
    if json {
        return Ok(serde_json::to_vec_pretty(&crate::analyze::with_headline(&rep))?);
    }
    let md = markdown_with_marks(&rep, dir, running, lang);
    Ok(super::guest_view::text_for(md, reader).into_bytes())
}

/// `GET /api/report/export`: the report as Markdown or JSON. It is built like the report itself:
/// one analysis at a time ([`build_permit`]), and the result is reused for [`REPORT_FRESH`]. The
/// copy of a reader that is not the owner has its own cache key (task 0491).
pub(super) async fn report_export(State(st): State<AppState>, Extension(role): Extension<Role>, Query(q): Query<ExportQuery>) -> ApiResult {
    let fmt = q.format.as_deref().unwrap_or("md");
    if !matches!(fmt, "md" | "json") {
        return Err(ApiError(StatusCode::BAD_REQUEST, "format must be md or json".into()));
    }
    let lang = match q.lang.as_deref().unwrap_or("en") {
        "en" => Lang::En,
        "uk" => Lang::Uk,
        _ => return Err(ApiError(StatusCode::BAD_REQUEST, "lang must be en or uk".into())),
    };
    let reader = Reader::of(&st, role).await;
    let (id, dir) = resolve_report_target(&st, &reader, q.session)?;
    let Some(dir) = dir else {
        return Err(ApiError(StatusCode::NOT_FOUND, "session has no recorded data yet".into()));
    };
    // The number of a place can move: a copy of an older state of the names is not reused.
    let who = reader.names().map_or("owner".to_string(), |n| format!("guest {:x}", n.state()));
    let key = format!("{}|{fmt}|{lang:?}|{who}", dir.display());
    let hit = st.reports.lock().unwrap_or_else(|e| e.into_inner()).get_export(&key);
    if let Some(hit) = hit {
        return Ok(hit.response());
    }
    let build = build_permit(&st).await?;
    let hit = st.reports.lock().unwrap_or_else(|e| e.into_inner()).get_export(&key);
    if let Some(hit) = hit {
        return Ok(hit.response());
    }
    let running = running_dir(&st).map(|(_, d)| d);
    let (cache, running_slot, json) = (st.reports.clone(), st.running.clone(), fmt == "json");
    let export = blocking_build(&st, build, move || {
        let is_running = running.as_deref() == Some(dir.as_path());
        let rep = analyze_report(&running_slot, &dir, running.as_deref())?;
        let slug = safe_slug(&reader.session_id(&id), "session");
        let body = export_body(rep, &dir, is_running, json, lang, &reader)?;
        let export = Arc::new(if json {
            Export { content_type: "application/json", filename: format!("linkwatch-{slug}.json"), body }
        } else {
            Export { content_type: "text/markdown; charset=utf-8", filename: format!("linkwatch-{slug}.md"), body }
        });
        cache.lock().unwrap_or_else(|e| e.into_inner()).put_export(key, export.clone());
        Ok::<_, anyhow::Error>(export)
    })
    .await?
    .map_err(internal)?;
    Ok(export.response())
}

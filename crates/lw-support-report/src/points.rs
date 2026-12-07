//! The point rows of the pack: one per session, with its status, and the before/after check of
//! the sessions that share a point.

use super::{SupportInput, SupportLang, i18n, redact::Redactor};
use crate::analyze::{IfaceReport, Report};
use crate::compare::{CompareReport, SessionRow};
use crate::session::SessionResult;
use crate::site::{RfPathEstimate, Site};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SupportPointRow {
    pub label: String,
    pub iface: String,
    pub bands: Vec<String>,
    /// `None`, as the next three, when the point has no measured time: no tick with probes.
    pub hours: Option<f64>,
    pub availability_pct: Option<f64>,
    pub outages_per_h: Option<f64>,
    pub micro_per_h: Option<f64>,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub loaded_net_rtt_med: Option<f64>,
    pub signal_med: Option<f64>,
    pub retry_rate_per_min: Option<f64>,
    pub speed_med_mbps: Option<f64>,
    pub distance_m: Option<f64>,
    pub walls_crossed: Option<u32>,
    pub obstacle_loss_db: Option<f64>,
    /// The status word, or "no data" (in the pack language) when there is no measured time.
    pub status: String,
}

fn best_point_status(row: &SessionRow, lang: SupportLang) -> String {
    if row.availability_pct < 99.0 || row.outages_per_h >= 1.0 || row.signal_med.is_some_and(lw_core::limits::is_weak_signal) {
        i18n::status_poor(lang).into()
    } else if row.availability_pct < 99.8
        || row.outages_per_h >= 0.25
        || row.micro_per_h >= 1.0
        || row.signal_med.is_some_and(|s| s < crate::pack_limits::DEGRADED_SIGNAL_DBM)
        || row.retry_rate_per_min.is_some_and(lw_core::limits::is_high_retry_rate)
        || row.loaded_net_rtt_med.is_some_and(|r| r >= crate::pack_limits::SLOW_LOADED_RTT_MS)
    {
        i18n::status_degraded(lang).into()
    } else {
        i18n::status_good(lang).into()
    }
}

/// Whether some interface of the session has a tick with probes. Without one the numbers of its
/// [`SessionRow`] are zeros that nobody measured.
pub(super) fn has_measured_time(r: &Report) -> bool {
    r.ifaces.iter().any(|i| i.ticks > 0)
}

/// The span of the session, or 0 for a point with no measured time: that span is not observation time.
pub(super) fn measured_hours(r: &Report) -> f64 {
    if has_measured_time(r) { r.hours } else { 0.0 }
}

fn point_row(label: String, row: &SessionRow, measured: bool, lang: SupportLang) -> SupportPointRow {
    let known = |v: f64| measured.then_some(v);
    SupportPointRow {
        label,
        iface: row.iface.clone(),
        bands: row.bands.clone(),
        hours: known(row.hours),
        availability_pct: known(row.availability_pct),
        outages_per_h: known(row.outages_per_h),
        micro_per_h: known(row.micro_per_h),
        gw_rtt_med: row.gw_rtt_med,
        net_rtt_med: row.net_rtt_med,
        loaded_net_rtt_med: row.loaded_net_rtt_med,
        signal_med: row.signal_med,
        retry_rate_per_min: row.retry_rate_per_min,
        speed_med_mbps: row.speed_med_mbps,
        distance_m: row.rf.as_ref().map(|r| r.distance_m),
        walls_crossed: row.rf.as_ref().map(|r| r.walls_crossed),
        obstacle_loss_db: row.rf.as_ref().map(|r| r.obstacle_loss_db),
        status: if measured { best_point_status(row, lang) } else { i18n::no_data(lang).into() },
    }
}

fn pick_primary_iface(r: &Report) -> Option<&IfaceReport> {
    r.ifaces.iter().filter(|i| i.ticks > 0).min_by(|a, b| a.availability_pct.total_cmp(&b.availability_pct)).or_else(|| r.ifaces.first())
}

/// The point row of a single session: its weakest interface stands for it.
fn single_session_row(s: &SessionResult, site: Option<&Site>) -> SessionRow {
    let p = pick_primary_iface(&s.report);
    let rf: Option<RfPathEstimate> =
        site.and_then(|site| s.meta.as_ref().and_then(|m| m.point.as_deref()).and_then(|pid| site.estimate_rf(pid)));
    let hours = s.report.hours;
    let per_h = |n: u32| if hours > 1e-4 { f64::from(n) / hours } else { 0.0 };
    let bands: Vec<String> =
        s.report.ifaces.iter().flat_map(|i| i.bands.iter().map(|b| b.band.clone())).collect::<BTreeSet<_>>().into_iter().collect();
    SessionRow {
        id: s.id.clone(),
        label: s.label.clone(),
        host: s.meta.as_ref().map_or_else(|| "-".into(), |m| m.host.clone()),
        point: s.meta.as_ref().and_then(|m| m.point.clone()),
        from: s.report.from,
        to: s.report.to,
        hours,
        iface: p.map_or_else(|| "-".into(), |i| i.iface.clone()),
        bands,
        availability_pct: p.map_or(0.0, |i| i.availability_pct),
        outages: p.map_or(0, |i| i.episodes),
        micro_drops: p.map_or(0, |i| i.micro_drops),
        stalls: p.map_or(0, |i| i.stalls),
        outages_per_h: p.map_or(0.0, |i| per_h(i.episodes)),
        micro_per_h: p.map_or(0.0, |i| per_h(i.micro_drops)),
        gw_rtt_med: p.and_then(|i| i.gw_rtt_med),
        net_rtt_med: p.and_then(|i| i.net_rtt_med),
        loaded_net_rtt_med: p.and_then(|i| i.loaded_net_rtt_med),
        signal_med: p.and_then(|i| i.signal_med),
        speed_med_mbps: p.and_then(|i| i.speed_med_mbps),
        retry_rate_per_min: p.and_then(|i| i.retry_rate_per_min),
        observer_incidents: s.report.observer_incidents,
        measured: has_measured_time(&s.report),
        rf,
    }
}

/// A row with its pack label and the index of its session.
type LabelledRow = (usize, String, SessionRow);

/// The point rows of the pack, from the comparison or from the one session, and the rows with
/// measured time for [`before_after_deltas`].
pub(super) fn build_rows(
    input: &SupportInput<'_>,
    cmp: Option<&CompareReport>,
    redactor: &Redactor,
    lang: SupportLang,
) -> (Vec<SupportPointRow>, Vec<LabelledRow>) {
    let label = |idx: usize, row: &SessionRow| redactor.point_label(idx, &row.label, i18n::point_word(lang));
    let mut points = Vec::new();
    let mut measured_rows = Vec::new();
    if let Some(cmp) = cmp {
        for (idx, row) in cmp.sessions.iter().enumerate() {
            let lbl = label(idx, row);
            let measured = has_measured_time(&input.sessions[idx].report);
            points.push(point_row(lbl.clone(), row, measured, lang));
            if measured {
                measured_rows.push((idx, lbl, row.clone()));
            }
        }
    } else if let Some(s) = input.sessions.first() {
        // One session has nothing to compare before and after.
        let row = single_session_row(s, input.site);
        points.push(point_row(label(0, &row), &row, has_measured_time(&s.report), lang));
    }
    (points, measured_rows)
}

/// Computes quantified Before/After deltas when >= 2 non-overlapping sessions share a point (S12).
pub(super) fn before_after_deltas(rows: &[(usize, String, SessionRow)], lang: SupportLang) -> Vec<String> {
    let mut by_point: BTreeMap<&str, Vec<&(usize, String, SessionRow)>> = BTreeMap::new();
    for item in rows {
        if let Some(pid) = item.2.point.as_deref() {
            by_point.entry(pid).or_default().push(item);
        }
    }
    let mut out = Vec::new();
    for mut grp in by_point.into_values() {
        if grp.len() < 2 {
            continue;
        }
        grp.sort_by_key(|item| item.2.from);
        let first = &grp[0].2;
        let last = &grp[grp.len() - 1].2;
        if let (Some(ft), Some(lt)) = (first.to, last.from)
            && ft <= lt
        {
            out.push(i18n::before_after_summary(
                lang,
                &grp[0].1,
                first.availability_pct,
                last.availability_pct,
                first.outages,
                last.outages,
                first.signal_med,
                last.signal_med,
                first.retry_rate_per_min,
                last.retry_rate_per_min,
            ));
        }
    }
    out
}

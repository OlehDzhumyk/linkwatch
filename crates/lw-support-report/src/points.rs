//! The point rows of the pack: one per session, with its status word, and the before/after check
//! of the sessions that share a point. The status rule is in `lw_core::pack_rules`.

use super::{SupportInput, SupportLang, i18n, redact::Redactor};
use crate::analyze::{Coverage, IfaceReport, Report};
use crate::compare::{CompareReport, SessionRow};
use crate::model::iface_alias;
use crate::session::SessionResult;
use crate::site::{RfPathEstimate, Site};
use lw_core::pack_rules::{PointStatus, point_status};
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
    /// The coverage of the path (task 0470), only when its not-measured time is long enough to
    /// show (`Coverage::needs_note`): the pack prints the coverage sentence under the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub coverage: Option<Coverage>,
}

pub(crate) fn status_word(status: Option<PointStatus>, lang: SupportLang) -> String {
    match status {
        Some(PointStatus::Good) => i18n::status_good(lang),
        Some(PointStatus::Degraded) => i18n::status_degraded(lang),
        Some(PointStatus::Poor) => i18n::status_poor(lang),
        None => i18n::no_data(lang),
    }
    .into()
}

fn point_row(label: String, row: &SessionRow, coverage: Option<Coverage>, lang: SupportLang) -> SupportPointRow {
    let measured = row.measured;
    let known = |v: f64| measured.then_some(v);
    let mut status = status_word(point_status(row), lang);
    if row.not_ranked {
        let mark = i18n::message(lang, &lw_model::msg!("cp_not_ranked", "not ranked"));
        status = format!("{status} ({mark})");
    }
    SupportPointRow {
        label,
        // A name made from a MAC leaves the host as its kind (ADR 0018 D5, task 0490).
        iface: iface_alias(&row.iface).into_owned(),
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
        status,
        coverage: coverage.filter(Coverage::needs_note),
    }
}

/// The coverage of the path of `row`, from the report of its session.
fn row_coverage(sessions: &[SessionResult], row: &SessionRow) -> Option<Coverage> {
    let s = sessions.iter().find(|s| s.id == row.id)?;
    s.report.ifaces.iter().find(|i| i.iface == row.iface).map(|i| i.coverage)
}

/// The path that the report shows first (`availability::lowest_path`); without a measured path, the
/// first configured one, whose row then has no measured time.
fn pick_primary_iface(r: &Report) -> Option<&IfaceReport> {
    lw_core::analyze::availability::lowest_path(r).or_else(|| r.ifaces.first())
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
        measured: SessionRow::measures(&s.report),
        not_ranked: false,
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
            points.push(point_row(lbl.clone(), row, row_coverage(input.sessions, row), lang));
            if row.measured {
                measured_rows.push((idx, lbl, row.clone()));
            }
        }
    } else if let Some(s) = input.sessions.first() {
        // One session has nothing to compare before and after.
        let row = single_session_row(s, input.site);
        points.push(point_row(label(0, &row), &row, row_coverage(input.sessions, &row), lang));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::TrustLevel;
    use crate::compare::{CompareOpts, compare};

    fn session(label: &str, level: TrustLevel) -> SessionResult {
        let iface = IfaceReport { iface: "wlo1".into(), ticks: 3600, availability_pct: 99.99, ..Default::default() };
        let mut report = Report { hours: 1.0, ifaces: vec![iface], ..Default::default() };
        report.observer_trust.level = level;
        SessionResult {
            id: label.into(),
            label: label.into(),
            meta: None,
            network: Default::default(),
            clock_synced: Some(true),
            clock_jumps: 0,
            gaps: vec![],
            report,
        }
    }

    /// Task 0222 (M15): the points table says which point is not ranked, in both languages.
    #[test]
    fn the_point_of_a_polluted_observer_is_marked_not_ranked() {
        let sessions = vec![session("a", TrustLevel::Polluted), session("b", TrustLevel::Clean)];
        let cmp = compare(sessions, &CompareOpts::default());
        for (lang, mark) in [(SupportLang::En, "not ranked"), (SupportLang::Uk, "не порівнюється")] {
            let status = |i: usize| point_row("p".into(), &cmp.sessions[i], None, lang).status;
            assert_eq!(status(0), format!("{} ({mark})", status(1)), "{lang:?}");
        }
    }
}

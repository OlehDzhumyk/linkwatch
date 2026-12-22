//! The point rows of the pack: one per session, with its status word, and the before/after check
//! of the sessions that share a point. The status rule is in `lw_core::pack_rules`.

use super::{SupportInput, SupportLang, i18n, redact::Redactor};
use crate::analyze::Coverage;
use crate::compare::{CompareReport, SessionRow, before_after};
use crate::model::iface_alias;
use crate::session::SessionResult;
use crate::site::Site;
use lw_core::pack_rules::{PointStatus, point_status};
use serde::Serialize;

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
        let mark = i18n::message(lang, &SessionRow::not_ranked_mark());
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

/// The point rows of the pack and, in the same order, the session rows that they show: from the
/// comparison, or the row of the one session.
pub(super) fn build_rows(
    input: &SupportInput<'_>,
    cmp: Option<&CompareReport>,
    redactor: &Redactor,
    lang: SupportLang,
) -> (Vec<SupportPointRow>, Vec<SessionRow>) {
    let rows: Vec<SessionRow> = match (cmp, input.sessions.first()) {
        (Some(cmp), _) => cmp.sessions.clone(),
        (None, Some(s)) => vec![one_session_row(s, input.site)],
        (None, None) => vec![],
    };
    let label = |idx: usize, row: &SessionRow| redactor.point_label(idx, &row.label, i18n::point_word(lang));
    let points = rows.iter().enumerate().map(|(i, row)| point_row(label(i, row), row, row_coverage(input.sessions, row), lang)).collect();
    (points, rows)
}

/// The row of the only session, with the estimate of the site plan that `Site::attach_rf` gives
/// the rows of a comparison.
fn one_session_row(s: &SessionResult, site: Option<&Site>) -> SessionRow {
    let mut row = SessionRow::of(s);
    row.rf = site.zip(row.point.as_deref()).and_then(|(site, point)| site.estimate_rf(point));
    row
}

/// The before/after findings (S12) of the points that were measured again later
/// (`compare::before_after`).
pub(super) fn before_after_deltas(rows: &[SessionRow], points: &[SupportPointRow], lang: SupportLang) -> Vec<String> {
    before_after(rows)
        .into_iter()
        .map(|(a, b)| {
            let (first, last) = (&rows[a], &rows[b]);
            i18n::before_after_summary(
                lang,
                &points[a].label,
                first.availability_pct,
                last.availability_pct,
                first.outages,
                last.outages,
                first.signal_med,
                last.signal_med,
                first.retry_rate_per_min,
                last.retry_rate_per_min,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::{IfaceReport, Report, TrustLevel};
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

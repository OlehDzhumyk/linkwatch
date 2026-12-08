//! Steps 4 and 5 of `compare`: the time with 2+ observers, and the clusters of network-caused
//! episodes across sessions within the clock tolerance.

use super::{CompareOpts, CorrelatedIncident, CorrelatedKind, SessionRow, kind, trust};
use crate::analyze::{Episode, SessionResult};
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;

/// Correlated incidents of the clusters with 2+ active observers, and the tallies by kind. A
/// cluster that only polluted observers saw is `not_confirmed` and in no tally. A polluted observer
/// that stayed up is not listed and does not count as active (rule M15).
pub(super) fn correlate(
    sessions: &[SessionResult],
    session_bands: &[BTreeSet<String>],
    opts: &CompareOpts,
    trust: &trust::Trust,
) -> (Vec<CorrelatedIncident>, kind::Tallies) {
    let mut correlated = Vec::new();
    let tol = Duration::milliseconds((opts.tolerance_s * 1000.0).round() as i64);
    let mut all_eps: Vec<(usize, &Episode)> = Vec::new();
    for (idx, s) in sessions.iter().enumerate() {
        for ep in &s.report.episodes {
            if ep.is_network_caused() {
                all_eps.push((idx, ep));
            }
        }
    }
    all_eps.sort_by(|(ia, a), (ib, b)| a.time_order(b).then(ia.cmp(ib)));

    struct Cluster<'a> {
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        items: Vec<(usize, &'a Episode)>,
    }
    let mut clusters: Vec<Cluster<'_>> = Vec::new();
    for (idx, ep) in all_eps {
        match clusters.last_mut() {
            Some(c) if ep.start <= c.end + tol => {
                c.end = c.end.max(ep.end);
                c.items.push((idx, ep));
            }
            _ => clusters.push(Cluster { start: ep.start, end: ep.end, items: vec![(idx, ep)] }),
        }
    }

    let mut tally = kind::Tallies::default();
    for c in clusters {
        let aff_idx: BTreeSet<usize> = c.items.iter().map(|(i, _)| *i).collect();
        let present: Vec<usize> =
            (0..sessions.len()).filter(|&i| aff_idx.contains(&i) || measured_during(&sessions[i], c.start, c.end, tol)).collect();
        let active: Vec<usize> = present.iter().copied().filter(|&i| aff_idx.contains(&i) || trust.is_clean(i)).collect();
        // `not_confirmed` claims nothing, so a polluted second point is enough to list it.
        let confirmed = trust.has_clean(&aff_idx);
        if if confirmed { active.len() } else { present.len() } < 2 {
            continue;
        }
        let unaff_idx: Vec<usize> = active.iter().copied().filter(|i| !aff_idx.contains(i)).collect();
        let affected: Vec<String> = aff_idx.iter().map(|&i| sessions[i].label.clone()).collect();
        let unaffected: Vec<String> = unaff_idx.iter().map(|&i| sessions[i].label.clone()).collect();

        let view =
            kind::ClusterView { items: &c.items, affected: &aff_idx, unaffected: &unaff_idx, active: active.len(), session_bands, trust };
        let (kind, detail) = if confirmed {
            kind::of(&view, |i| sessions[i].label.clone(), &mut tally)
        } else {
            (CorrelatedKind::NotConfirmed, trust::NOT_CONFIRMED.to_string())
        };
        correlated.push(CorrelatedIncident { start: c.start, end: c.end, kind, detail, affected, unaffected });
    }
    (correlated, tally)
}

/// Whether `s` measured from `start` to `end`: it has probe ticks, covers the time and has no gap in it.
fn measured_during(s: &SessionResult, start: DateTime<Utc>, end: DateTime<Utc>, tol: Duration) -> bool {
    let (Some(f), Some(t)) = (s.report.from, s.report.to) else { return false };
    let covered = f <= end + tol && t >= start - tol;
    let gapped = s.gaps.iter().any(|(gs, ge)| *gs < end + tol && *ge > start - tol);
    SessionRow::measures(&s.report) && covered && !gapped
}

/// Hours when 2 or more sessions were active at the same time.
pub(super) fn total_multi_observer_hours(sessions: &[SessionResult]) -> f64 {
    let mut pts: Vec<(DateTime<Utc>, i32)> = Vec::new();
    for s in sessions {
        if let (Some(f), Some(t)) = (s.report.from, s.report.to)
            && t > f
        {
            pts.push((f, 1));
            pts.push((t, -1));
        }
    }
    pts.sort_by_key(|(t, d)| (*t, *d));
    let mut active = 0i32;
    let mut prev: Option<DateTime<Utc>> = None;
    let mut total_ms = 0i64;
    for (t, d) in pts {
        if active >= 2
            && let Some(p) = prev
            && t > p
        {
            total_ms += (t - p).num_milliseconds();
        }
        active += d;
        prev = Some(t);
    }
    total_ms as f64 / 3_600_000.0
}

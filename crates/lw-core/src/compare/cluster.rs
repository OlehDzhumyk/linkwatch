//! Steps 4 and 5 of `compare`: the time with 2+ observers, and the clusters of network-caused
//! episodes across sessions within the clock tolerance.

use super::{CompareOpts, CorrelatedIncident, CorrelatedKind, SessionRow, kind, trust};
use crate::analyze::{Episode, SessionResult};
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;

/// Overlapping network-caused episodes, within the clock tolerance.
struct Cluster<'a> {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    items: Vec<(usize, &'a Episode)>,
}

impl Cluster<'_> {
    /// The sessions with an episode in the cluster.
    fn sessions(&self) -> BTreeSet<usize> {
        self.items.iter().map(|(i, _)| *i).collect()
    }

    /// Whether the cluster and `o` overlap, within `tol`.
    fn touches(&self, o: &Cluster<'_>, tol: Duration) -> bool {
        self.start <= o.end + tol && o.start <= self.end + tol
    }
}

/// The clusters of the network-caused episodes of the sessions that `keep` selects, in time order.
fn clusters<'a>(sessions: &'a [SessionResult], tol: Duration, keep: impl Fn(usize) -> bool) -> Vec<Cluster<'a>> {
    let mut eps: Vec<(usize, &Episode)> = sessions
        .iter()
        .enumerate()
        .filter(|&(i, _)| keep(i))
        .flat_map(|(i, s)| s.report.episodes.iter().filter(|ep| ep.is_network_caused()).map(move |ep| (i, ep)))
        .collect();
    eps.sort_by(|(ia, a), (ib, b)| a.time_order(b).then(ia.cmp(ib)));
    let mut out: Vec<Cluster<'_>> = Vec::new();
    for (idx, ep) in eps {
        match out.last_mut() {
            Some(c) if ep.start <= c.end + tol => {
                c.end = c.end.max(ep.end);
                c.items.push((idx, ep));
            }
            _ => out.push(Cluster { start: ep.start, end: ep.end, items: vec![(idx, ep)] }),
        }
    }
    out
}

/// Correlated incidents of the clusters with 2+ active observers, and the tallies by kind (rule
/// M15, task 0412). A polluted observer, failed or up, takes no part in an incident that a clean
/// observer saw: its episodes are clustered apart, it is not listed, and it is not counted as active.
/// So the kind and the detail are the ones without it. A cluster that only polluted observers saw,
/// at a time when no clean observer failed, is `not_confirmed` and in no tally.
pub(super) fn correlate(
    sessions: &[SessionResult],
    session_bands: &[BTreeSet<String>],
    opts: &CompareOpts,
    trust: &trust::Trust,
) -> (Vec<CorrelatedIncident>, kind::Tallies) {
    let tol = Duration::milliseconds((opts.tolerance_s * 1000.0).round() as i64);
    let label = |i: usize| sessions[i].label.clone();
    let present = |c: &Cluster<'_>, aff: &BTreeSet<usize>| -> Vec<usize> {
        (0..sessions.len()).filter(|&i| aff.contains(&i) || measured_during(&sessions[i], c.start, c.end, tol)).collect()
    };
    let mut correlated = Vec::new();
    let mut tally = kind::Tallies::default();
    let confirmed = clusters(sessions, tol, |i| trust.is_clean(i));
    for c in &confirmed {
        let aff = c.sessions();
        let active: Vec<usize> = present(c, &aff).into_iter().filter(|&i| trust.is_clean(i)).collect();
        if active.len() < 2 {
            continue;
        }
        let unaff: Vec<usize> = active.iter().copied().filter(|i| !aff.contains(i)).collect();
        let view = kind::ClusterView { items: &c.items, affected: &aff, unaffected: &unaff, active: active.len(), session_bands };
        let (kind, detail) = kind::of(&view, label, &mut tally);
        let (affected, unaffected) = (aff.iter().map(|&i| label(i)).collect(), unaff.iter().map(|&i| label(i)).collect());
        correlated.push(CorrelatedIncident { start: c.start, end: c.end, kind, detail, affected, unaffected });
    }
    // `not_confirmed` claims nothing, so a polluted second point is enough to list it.
    for c in clusters(sessions, tol, |i| !trust.is_clean(i)) {
        let (aff, present) = (c.sessions(), present(&c, &c.sessions()));
        if confirmed.iter().any(|k| k.touches(&c, tol)) || present.len() < 2 {
            continue;
        }
        let affected = aff.iter().map(|&i| label(i)).collect();
        let unaffected = present.into_iter().filter(|&i| trust.is_clean(i)).map(label).collect();
        let (kind, detail) = (CorrelatedKind::NotConfirmed, trust::NOT_CONFIRMED.to_string());
        correlated.push(CorrelatedIncident { start: c.start, end: c.end, kind, detail, affected, unaffected });
    }
    correlated.sort_by_key(|ci| ci.start);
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

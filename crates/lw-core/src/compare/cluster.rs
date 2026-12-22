//! Steps 4 and 5 of `compare`: the time with 2+ observers, and the clusters of network-caused
//! episodes across sessions within the clock tolerance.

use super::{CompareOpts, CorrelatedIncident, CorrelatedKind, SessionRow, kind, trust};
use crate::analyze::{Episode, SessionResult, limits};
use chrono::{DateTime, Duration, Utc};
use std::collections::BTreeSet;

/// Overlapping network-caused episodes, within the clock tolerance.
struct Cluster<'a> {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    items: Vec<(usize, &'a Episode)>,
}

impl<'a> Cluster<'a> {
    /// The sessions with an episode in the cluster.
    fn sessions(&self) -> BTreeSet<usize> {
        self.items.iter().map(|(i, _)| *i).collect()
    }

    /// Shorter than [`limits::SHORT_PART_S`].
    fn is_short(&self) -> bool {
        self.end - self.start < Duration::seconds(limits::SHORT_PART_S)
    }

    fn overlaps(&self, (from, to): Span) -> bool {
        self.start < to && from < self.end
    }

    /// The parts of the cluster outside every cluster of `others` (each widened by `tol`), each with
    /// the episodes that overlap it. A part with no episode is left out.
    fn outside(&self, others: &[Cluster<'_>], tol: Duration) -> Vec<Cluster<'a>> {
        let mut parts = vec![(self.start, self.end)];
        for o in others {
            let (cut_from, cut_to) = (o.start - tol, o.end + tol);
            let split = |(f, t): Span| [(f, t.min(cut_from)), (f.max(cut_to), t)];
            parts = parts.into_iter().flat_map(split).filter(|(f, t)| f < t).collect();
        }
        let part = |(start, end): Span| {
            let items: Vec<_> = self.items.iter().copied().filter(|(_, ep)| ep.start <= end && start <= ep.end).collect();
            (!items.is_empty()).then_some(Cluster { start, end, items })
        };
        parts.into_iter().filter_map(part).collect()
    }
}

type Span = (DateTime<Utc>, DateTime<Utc>);

/// One `not_confirmed` row: parts of one polluted cluster, in time order, never empty.
struct Row<'a> {
    parts: Vec<Cluster<'a>>,
}

impl Row<'_> {
    fn span(&self) -> Span {
        (self.parts[0].start, self.parts[self.parts.len() - 1].end)
    }

    fn sessions(&self) -> BTreeSet<usize> {
        self.parts.iter().flat_map(Cluster::sessions).collect()
    }
}

/// The rows of the parts of one polluted cluster (task 0599): a short part
/// ([`limits::SHORT_PART_S`]) is the edge of the part beside it and no outage of its own, so it
/// joins the row before it, or the next part joins it. Two long parts stay two rows.
fn join_short(parts: Vec<Cluster<'_>>) -> Vec<Row<'_>> {
    let mut rows: Vec<Row<'_>> = Vec::new();
    for p in parts {
        match rows.last_mut() {
            Some(r) if p.is_short() || r.parts.iter().all(Cluster::is_short) => r.parts.push(p),
            _ => rows.push(Row { parts: vec![p] }),
        }
    }
    rows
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
/// So the kind and the detail are the ones without it. The parts of a cluster that only polluted
/// observers saw, outside the clusters of clean observers, are `not_confirmed` and in no tally; a
/// short part is no row of its own ([`join_short`]).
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
    // Only the parts outside every clean cluster: a clean point failed in the rest (task 0412 r1 f2).
    let polluted = clusters(sessions, tol, |i| !trust.is_clean(i));
    for c in &polluted {
        let mut parts = c.outside(&confirmed, tol);
        parts.retain(|p| present(p, &p.sessions()).len() >= 2);
        for row in join_short(parts) {
            let failed = row.sessions();
            // A clean point that failed between two parts of the row did not stay up.
            let failed_between = |i: &usize| confirmed.iter().any(|o| o.overlaps(row.span()) && o.sessions().contains(i));
            let mut up: BTreeSet<usize> = (0..sessions.len()).filter(|&i| trust.is_clean(i)).collect();
            for p in &row.parts {
                let here = present(p, &failed);
                up.retain(|i| here.contains(i) && !failed_between(i));
            }
            correlated.push(CorrelatedIncident {
                start: row.span().0,
                end: row.span().1,
                kind: CorrelatedKind::NotConfirmed,
                detail: trust::not_confirmed(row.parts.len()),
                affected: failed.into_iter().map(label).collect(),
                unaffected: up.into_iter().map(label).collect(),
            });
        }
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

#[cfg(test)]
#[path = "cluster_tests.rs"]
mod tests;

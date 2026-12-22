//! Steps 4 and 5 of `compare`: the time with 2+ observers, and the clusters of network-caused
//! episodes across sessions within the clock tolerance.

use super::span::Span;
use super::stayed_up::{partly_up, stayed_up};
use super::{CompareOpts, CorrelatedIncident, CorrelatedKind, kind, trust};
use crate::analyze::{Episode, IfaceReport, SessionResult, limits};
use crate::model::IfaceRole;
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

    /// Whether this part is only the edge that a clean failure left: it is shorter than
    /// [`limits::SHORT_PART_S`], and each episode in it goes on where a clean cluster cut the part off.
    /// An episode that starts and ends inside the part is an outage of its own.
    fn is_edge(&self) -> bool {
        let goes_on = |ep: &Episode| ep.start < self.start || self.end < ep.end;
        self.end - self.start < Duration::seconds(limits::SHORT_PART_S) && self.items.iter().all(|(_, ep)| goes_on(ep))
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
/// short edge beside a clean failure is no row ([`Cluster::is_edge`]).
///
/// A point with no network-caused episode in the cluster is a witness only when it stayed up
/// ([`stayed_up`], task 0613). A clean point with a path that was up for a real part ([`partly_up`]) is not
/// listed, but it counts as active and keeps the kind from being `shared_outage`. Any other point
/// takes no part; only the text of a local or band outage gives the number of such clean points
/// (`kind::of`). One failed point without a witness makes no incident.
pub(super) fn correlate(
    sessions: &[SessionResult],
    session_bands: &[BTreeSet<String>],
    opts: &CompareOpts,
    trust: &trust::Trust,
) -> (Vec<CorrelatedIncident>, kind::Tallies) {
    let tol = opts.tolerance();
    let label = |i: usize| sessions[i].label.clone();
    let present = |c: &Cluster<'_>, aff: &BTreeSet<usize>| -> Vec<usize> {
        (0..sessions.len()).filter(|&i| aff.contains(&i) || stayed_up(&sessions[i], (c.start, c.end), tol)).collect()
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
        let left_out: Vec<usize> = (0..sessions.len()).filter(|i| trust.is_clean(*i) && !active.contains(i)).collect();
        // The paths that were up for a part, by point.
        let partly: Vec<Vec<&IfaceReport>> =
            left_out.iter().map(|&i| partly_up(&sessions[i], (c.start, c.end), tol)).filter(|paths| !paths.is_empty()).collect();
        let view = kind::ClusterView {
            items: &c.items,
            affected: &aff,
            unaffected: &unaff,
            partly_up: partly.len(),
            no_proof: left_out.len() - partly.len(),
            radio_partly_up: partly.iter().flatten().any(|path| path.role == Some(IfaceRole::Wifi)),
            session_bands,
        };
        let (kind, detail) = kind::of(&view, label, &mut tally);
        let (affected, unaffected) = (aff.iter().map(|&i| label(i)).collect(), unaff.iter().map(|&i| label(i)).collect());
        correlated.push(CorrelatedIncident { start: c.start, end: c.end, kind, detail, affected, unaffected });
    }
    // `not_confirmed` claims nothing, so a polluted second point is enough to list it.
    // Only the parts outside every clean cluster: a clean point failed in the rest (task 0412 r1 f2).
    let polluted = clusters(sessions, tol, |i| !trust.is_clean(i));
    let parts = polluted.iter().flat_map(|c| c.outside(&confirmed, tol)).filter(|part| !part.is_edge());
    for c in parts {
        let (aff, present) = (c.sessions(), present(&c, &c.sessions()));
        if present.len() < 2 {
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

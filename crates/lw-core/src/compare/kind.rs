//! The kind of one correlated incident: which observers failed together, and what that blames.

use super::CorrelatedKind;
use crate::analyze::Episode;
use crate::model::{IfaceRole, Verdict};
use std::collections::{BTreeMap, BTreeSet};

/// One cluster of overlapping episodes of clean observers, with the clean sessions that failed in
/// it or were up. A polluted observer (rule M15, task 0412) and a point that was down with another
/// cause (task 0613) are in no view.
pub(super) struct ClusterView<'a> {
    /// The episodes, each with the index of its session.
    pub items: &'a [(usize, &'a Episode)],
    /// Sessions with an episode in the cluster.
    pub affected: &'a BTreeSet<usize>,
    /// Sessions that stayed up during the cluster (`stayed_up::stayed_up`).
    pub unaffected: &'a [usize],
    /// Number of other sessions with a path that was up for a real part of the cluster (`stayed_up::partly_up`).
    pub partly_up: usize,
    /// Number of the other clean sessions: they proved nothing for the cluster.
    pub no_proof: usize,
    /// One of these paths is Wi-Fi, so the radio of the router worked in that part.
    pub radio_partly_up: bool,
    /// The Wi-Fi bands of every session, by index.
    pub session_bands: &'a [BTreeSet<String>],
}

/// The counts of the findings: shared, Wi-Fi-only, local (by session) and band outages.
#[derive(Default)]
pub(super) struct Tallies {
    pub shared: u32,
    pub wifi_only: u32,
    pub local: BTreeMap<usize, u32>,
    pub band: BTreeMap<String, u32>,
}

/// The kind and the detail text of a cluster; counts it in `t`. `label` names a session.
///
/// A cluster in which every episode is a DNS failure is never local or band-specific: such an
/// episode proves that the radio carried traffic (`Verdict::proves_radio_carried_traffic`), so it
/// is no Wi-Fi fault at that point (review 0300 R4).
///
/// Only the cable of a clean observer makes an outage Wi-Fi-only: the view has no polluted one. That
/// cable is the proof, so another point that was partly up changes nothing, except a Wi-Fi one: for
/// it the radio worked. An outage beside any partly-up point is never shared (review 0613 r1 f1). The
/// text of a local or band outage names such points, and the ones without any proof ([`only_these`]).
pub(super) fn of(c: &ClusterView, label: impl Fn(usize) -> String, t: &mut Tallies) -> (CorrelatedKind, String) {
    let aff_bands: BTreeSet<String> = c.items.iter().filter_map(|(_, ep)| ep.band.clone()).collect();
    let unaff_other_band = !aff_bands.is_empty() && c.unaffected.iter().any(|&i| c.session_bands[i].iter().any(|b| !aff_bands.contains(b)));
    let all_wifi = !c.items.is_empty() && c.items.iter().all(|(_, ep)| ep.role == IfaceRole::Wifi);
    let wired_stayed_up = c.items.iter().any(|(_, ep)| ep.cause == Verdict::WifiProblem);
    let radio_carried = !c.items.is_empty() && c.items.iter().all(|(_, ep)| ep.cause.proves_radio_carried_traffic());
    let failed = c.affected.len();
    let active = failed + c.unaffected.len() + c.partly_up;
    if c.unaffected.is_empty() && all_wifi && wired_stayed_up && !c.radio_partly_up {
        t.wifi_only += 1;
        let on = if aff_bands.len() == 1 { aff_bands.iter().next().map(|b| format!(" on {b}")).unwrap_or_default() } else { String::new() };
        let detail =
            format!("all {failed} active Wi-Fi observers failed{on} while a co-located wired path stayed online (AP / Wi-Fi radio issue)");
        return (CorrelatedKind::WifiOnlyOutage, detail);
    }
    if c.unaffected.is_empty() && c.partly_up == 0 {
        t.shared += 1;
        return (CorrelatedKind::SharedOutage, format!("all {active} active observers failed simultaneously (router / line / ISP)"));
    }
    if !radio_carried
        && c.affected.len() == 1
        && let Some(&only) = c.affected.iter().next()
    {
        *t.local.entry(only).or_default() += 1;
        let who = format!("{} failed while {} other observer(s) stayed online (local Wi-Fi)", label(only), c.unaffected.len());
        return (CorrelatedKind::LocalOnly, only_these(&who, c));
    }
    if !radio_carried
        && aff_bands.len() == 1
        && unaff_other_band
        && let Some(b) = aff_bands.into_iter().next()
    {
        *t.band.entry(b.clone()).or_default() += 1;
        let who = format!("{b} observers failed while other band(s) stayed online");
        return (CorrelatedKind::BandSpecific, only_these(&who, c));
    }
    (CorrelatedKind::PartialOverlap, format!("{failed} of {active} active observers failed"))
}

/// "only `who`", or `who` with the numbers of the clean points that were up for a part and of the ones
/// that proved nothing: these can have failed too (reviews 0613 r2 f4, 0622 r1 f5).
fn only_these(who: &str, c: &ClusterView) -> String {
    let mut text = if c.partly_up + c.no_proof == 0 { format!("only {who}") } else { who.to_string() };
    for (n, what) in [(c.partly_up, "proven up only for a part of that time"), (c.no_proof, "with no proof for that time")] {
        if n > 0 {
            text += &format!("; {n} other observer(s) {what}");
        }
    }
    text
}

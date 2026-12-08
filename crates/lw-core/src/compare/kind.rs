//! The kind of one correlated incident: which observers failed together, and what that blames.

use super::{CorrelatedKind, trust::Trust};
use crate::analyze::Episode;
use crate::model::{IfaceRole, Verdict};
use std::collections::{BTreeMap, BTreeSet};

/// One cluster of overlapping episodes, with the sessions that were active during it.
pub(super) struct ClusterView<'a> {
    /// The episodes, each with the index of its session.
    pub items: &'a [(usize, &'a Episode)],
    /// Sessions with an episode in the cluster.
    pub affected: &'a BTreeSet<usize>,
    /// Active sessions without an episode in the cluster.
    pub unaffected: &'a [usize],
    /// Number of active sessions.
    pub active: usize,
    /// The Wi-Fi bands of every session, by index.
    pub session_bands: &'a [BTreeSet<String>],
    /// Which observers are polluted (rule M15).
    pub trust: &'a Trust,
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
/// Only the cable of a clean observer makes an outage Wi-Fi-only. When only a polluted observer's
/// cable stayed up, the cluster is a partial overlap: it names no AP fault and no line fault (M15).
pub(super) fn of(c: &ClusterView, label: impl Fn(usize) -> String, t: &mut Tallies) -> (CorrelatedKind, String) {
    let aff_bands: BTreeSet<String> = c.items.iter().filter_map(|(_, ep)| ep.band.clone()).collect();
    let unaff_other_band = !aff_bands.is_empty() && c.unaffected.iter().any(|&i| c.session_bands[i].iter().any(|b| !aff_bands.contains(b)));
    let all_wifi = !c.items.is_empty() && c.items.iter().all(|(_, ep)| ep.role == IfaceRole::Wifi);
    let wired_up = |clean: bool| c.items.iter().any(|(i, ep)| c.trust.is_clean(*i) == clean && ep.cause == Verdict::WifiProblem);
    let wired_stayed_up = wired_up(true);
    let only_polluted_wire = all_wifi && !wired_stayed_up && wired_up(false);
    let radio_carried = !c.items.is_empty() && c.items.iter().all(|(_, ep)| ep.cause.proves_radio_carried_traffic());
    let active = c.active;
    if c.unaffected.is_empty() && all_wifi && wired_stayed_up {
        t.wifi_only += 1;
        let on = if aff_bands.len() == 1 { aff_bands.iter().next().map(|b| format!(" on {b}")).unwrap_or_default() } else { String::new() };
        let detail =
            format!("all {active} active Wi-Fi observers failed{on} while a co-located wired path stayed online (AP / Wi-Fi radio issue)");
        return (CorrelatedKind::WifiOnlyOutage, detail);
    }
    if c.unaffected.is_empty() && !only_polluted_wire {
        t.shared += 1;
        return (CorrelatedKind::SharedOutage, format!("all {active} active observers failed simultaneously (router / line / ISP)"));
    }
    if !radio_carried
        && c.affected.len() == 1
        && let Some(&only) = c.affected.iter().next()
    {
        *t.local.entry(only).or_default() += 1;
        let detail = format!("only {} failed while {} other observer(s) stayed online (local Wi-Fi)", label(only), c.unaffected.len());
        return (CorrelatedKind::LocalOnly, detail);
    }
    if !radio_carried
        && aff_bands.len() == 1
        && unaff_other_band
        && let Some(b) = aff_bands.into_iter().next()
    {
        *t.band.entry(b.clone()).or_default() += 1;
        return (CorrelatedKind::BandSpecific, format!("only {b} observers failed while other band(s) stayed online"));
    }
    // Every active observer failed: a count would read as "all" beside "partial".
    let detail = if c.unaffected.is_empty() && only_polluted_wire {
        "only a polluted observer's wired path stayed online: no AP or line fault is named".to_string()
    } else {
        format!("{} of {active} active observers failed", c.affected.len())
    };
    (CorrelatedKind::PartialOverlap, detail)
}

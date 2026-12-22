//! Step 3 of `compare`: the one table row per session, and which rows a before/after check pairs.
//! The support pack of one session makes its row here too (task 0295).

use super::SessionRow;
use crate::analyze::{
    IfaceReport, SessionResult,
    availability::{lowest_path, lowest_wifi_path},
};
use std::collections::{BTreeMap, BTreeSet};

/// Below this many hours a rate per hour has no meaning: 0.36 s is less than one tick.
const MIN_HOURS_FOR_RATE: f64 = 1e-4;

impl SessionRow {
    /// The row of one session, with the numbers of the path that its report shows first
    /// (`availability::lowest_path`). Without a measured path it is the first configured one, and
    /// `measured` is false. The signal and the retry rate are always those of the measured Wi-Fi
    /// path, so a weak radio stays visible when the row shows the cable.
    #[must_use]
    pub fn of(s: &SessionResult) -> Self {
        let r = &s.report;
        let p: Option<&IfaceReport> = lowest_path(r).or_else(|| r.ifaces.first());
        let radio = lowest_wifi_path(r);
        let per_h = |n: u32| if r.hours > MIN_HOURS_FOR_RATE { f64::from(n) / r.hours } else { 0.0 };
        let bands: BTreeSet<&str> = r.ifaces.iter().flat_map(|i| i.bands.iter().map(|b| b.band.as_str())).collect();
        Self {
            id: s.id.clone(),
            label: s.label.clone(),
            host: s.meta.as_ref().map_or_else(|| "-".into(), |m| m.host.clone()),
            point: s.meta.as_ref().and_then(|m| m.point.clone()),
            from: r.from,
            to: r.to,
            hours: r.hours,
            iface: p.map_or_else(|| "-".into(), |i| i.iface.clone()),
            bands: bands.into_iter().map(String::from).collect(),
            availability_pct: p.map_or(0.0, |i| i.availability_pct),
            outages: p.map_or(0, |i| i.episodes),
            micro_drops: p.map_or(0, |i| i.micro_drops),
            stalls: p.map_or(0, |i| i.stalls),
            outages_per_h: p.map_or(0.0, |i| per_h(i.episodes)),
            micro_per_h: p.map_or(0.0, |i| per_h(i.micro_drops)),
            gw_rtt_med: p.and_then(|i| i.gw_rtt_med),
            net_rtt_med: p.and_then(|i| i.net_rtt_med),
            loaded_net_rtt_med: p.and_then(|i| i.loaded_net_rtt_med),
            signal_med: radio.and_then(|i| i.signal_med),
            speed_med_mbps: p.and_then(|i| i.speed_med_mbps),
            retry_rate_per_min: radio.and_then(|i| i.retry_rate_per_min),
            observer_incidents: r.observer_incidents,
            measured: Self::measures(r),
            not_ranked: false,
            rf: None,
        }
    }
}

/// The first and the last measured row of each point that was measured two or more times, when
/// the first ended before the last began: the pairs of a before/after check, as indexes into
/// `rows`, in point order.
#[must_use]
pub fn before_after(rows: &[SessionRow]) -> Vec<(usize, usize)> {
    let mut by_point: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, row) in rows.iter().enumerate().filter(|(_, r)| r.measured) {
        if let Some(point) = row.point.as_deref() {
            by_point.entry(point).or_default().push(i);
        }
    }
    let pair = |mut of_point: Vec<usize>| {
        of_point.sort_by_key(|&i| rows[i].from);
        let (first, last) = (*of_point.first()?, *of_point.last()?);
        (first != last && rows[first].to? <= rows[last].from?).then_some((first, last))
    };
    by_point.into_values().filter_map(pair).collect()
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;

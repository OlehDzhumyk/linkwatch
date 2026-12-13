//! Step 3 of `compare`: one table row per session, from its primary path, and the session bands.

use super::SessionRow;
use crate::analyze::SessionResult;
use crate::model::IfaceRole;
use std::collections::BTreeSet;

/// The row of one session (its Wi-Fi path with the most ticks first) and the bands it used.
pub(super) fn session_row(s: &SessionResult) -> (SessionRow, BTreeSet<String>) {
    let primary = s
        .report
        .ifaces
        .iter()
        .filter(|i| i.measured())
        .max_by_key(|i| (i.role == Some(IfaceRole::Wifi), i.ticks))
        .or_else(|| s.report.ifaces.first());
    let mut bands = BTreeSet::new();
    for i in &s.report.ifaces {
        for b in &i.bands {
            bands.insert(b.band.clone());
        }
    }
    let band_set = bands.clone();

    let hours = s.report.hours;
    let div_h = if hours > 1e-4 { hours } else { 1.0 };
    let (iface, avail, outs, micros, stalls, gw, net, loaded_net, sig, spd, retry) = match primary {
        Some(p) => (
            p.iface.clone(),
            p.availability_pct,
            p.episodes,
            p.micro_drops,
            p.stalls,
            p.gw_rtt_med,
            p.net_rtt_med,
            p.loaded_net_rtt_med,
            p.signal_med,
            p.speed_med_mbps,
            p.retry_rate_per_min,
        ),
        None => ("-".into(), 0.0, 0, 0, 0, None, None, None, None, None, None),
    };
    let row = SessionRow {
        id: s.id.clone(),
        label: s.label.clone(),
        host: s.meta.as_ref().map_or_else(|| "-".into(), |m| m.host.clone()),
        point: s.meta.as_ref().and_then(|m| m.point.clone()),
        from: s.report.from,
        to: s.report.to,
        hours,
        iface,
        bands: bands.into_iter().collect(),
        availability_pct: avail,
        outages: outs,
        micro_drops: micros,
        stalls,
        outages_per_h: if hours > 1e-4 { f64::from(outs) / div_h } else { 0.0 },
        micro_per_h: if hours > 1e-4 { f64::from(micros) / div_h } else { 0.0 },
        gw_rtt_med: gw,
        net_rtt_med: net,
        loaded_net_rtt_med: loaded_net,
        signal_med: sig,
        speed_med_mbps: spd,
        retry_rate_per_min: retry,
        observer_incidents: s.report.observer_incidents,
        measured: SessionRow::measures(&s.report),
        not_ranked: false,
        rf: None,
    };
    (row, band_set)
}

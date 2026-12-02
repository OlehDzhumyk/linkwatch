//! Multi-observer and multi-session comparison (`linkwatch compare`).
//!
//! Recognises whether sessions were recorded on the same network via their
//! [`NetworkFingerprint`], aligns overlapping sessions in UTC within a configurable
//! clock tolerance, excludes observer-origin faults, and separates shared outages
//! (router/line/ISP) from local Wi-Fi or band-specific problems. Also provides
//! side-by-side comparison for sequential runs (e.g. bedroom 1 vs bedroom 2, or 2.4 vs 5 GHz).

use crate::analyze::{Episode, SessionResult};
use crate::model::{IfaceRole, Msg, NetworkFingerprint, Verdict};
use chrono::{DateTime, Duration, FixedOffset, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct CompareOpts {
    pub tolerance_s: f64,
}

impl Default for CompareOpts {
    fn default() -> Self {
        Self { tolerance_s: 2.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum NetworkMatch {
    Same,
    Likely,
    Different,
    Unknown,
}

/// Compares two sessions' network fingerprints to tell whether they tested the same network.
pub(crate) fn match_networks(a: &NetworkFingerprint, b: &NetworkFingerprint) -> (NetworkMatch, Msg) {
    use crate::msg;
    let a_mac = a.gateway_mac.as_deref().map(str::to_ascii_lowercase);
    let b_mac = b.gateway_mac.as_deref().map(str::to_ascii_lowercase);
    if let (Some(ma), Some(mb)) = (&a_mac, &b_mac)
        && ma == mb
    {
        return (NetworkMatch::Same, msg!("n_same_mac", "same gateway MAC ({mac})", mac = ma));
    }
    let a_bss: BTreeSet<String> = a.bssids.iter().map(|s| s.to_ascii_lowercase()).collect();
    let b_bss: BTreeSet<String> = b.bssids.iter().map(|s| s.to_ascii_lowercase()).collect();
    if let Some(shared) = a_bss.intersection(&b_bss).next() {
        return (NetworkMatch::Same, msg!("n_same_bssid", "shared router BSSID ({bssid})", bssid = shared));
    }
    if let (Some(ma), Some(mb)) = (&a_mac, &b_mac) {
        return (NetworkMatch::Different, msg!("n_diff_mac", "different gateway MACs ({a} vs {b})", a = ma, b = mb));
    }
    if let (Some(sa), Some(sb)) = (&a.subnet, &b.subnet)
        && sa != sb
    {
        return (NetworkMatch::Different, msg!("n_diff_subnet", "different subnets ({a} vs {b})", a = sa, b = sb));
    }
    if let (Some(ia), Some(ib)) = (a.isp_hop, b.isp_hop)
        && ia != ib
    {
        return (NetworkMatch::Different, msg!("n_diff_isp", "different ISP first hops ({a} vs {b})", a = ia, b = ib));
    }
    if let (Some(ga), Some(gb)) = (a.gateway_ip, b.gateway_ip)
        && ga != gb
    {
        return (NetworkMatch::Different, msg!("n_diff_gw", "different gateway IPs ({a} vs {b})", a = ga, b = gb));
    }
    if a.gateway_ip.is_some() && a.gateway_ip == b.gateway_ip && a.subnet.is_some() && a.subnet == b.subnet {
        if a.isp_hop.is_some() && a.isp_hop == b.isp_hop {
            return (NetworkMatch::Likely, msg!("n_likely_isp", "same gateway IP, subnet and ISP hop (gateway MAC unknown)"));
        }
        return (NetworkMatch::Likely, msg!("n_likely", "same gateway IP, subnet (gateway MAC unknown)"));
    }
    (NetworkMatch::Unknown, msg!("n_unknown", "insufficient network fingerprint data"))
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PairMatch {
    pub a: String,
    pub b: String,
    pub match_kind: NetworkMatch,
    pub reason: String,
    pub reason_msg: Msg,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SessionRow {
    pub id: String,
    pub label: String,
    pub host: String,
    pub point: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub hours: f64,
    pub iface: String,
    pub bands: Vec<String>,
    pub availability_pct: f64,
    pub outages: u32,
    pub micro_drops: u32,
    pub stalls: u32,
    pub outages_per_h: f64,
    pub micro_per_h: f64,
    pub gw_rtt_med: Option<f64>,
    pub net_rtt_med: Option<f64>,
    pub loaded_net_rtt_med: Option<f64>,
    pub signal_med: Option<f64>,
    pub speed_med_mbps: Option<f64>,
    pub retry_rate_per_min: Option<f64>,
    pub observer_incidents: u32,
    /// Filled by the caller from a site plan (`Site::attach_rf`); `None` in `compare` itself.
    pub rf: Option<RfPathEstimate>,
}

/// RF obstacle attenuation estimate from the nearest router/AP in the same building.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RfPathEstimate {
    pub router_point: String,
    pub distance_m: f64,
    pub walls_crossed: u32,
    pub floors_crossed: u32,
    pub obstacle_loss_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CorrelatedKind {
    SharedOutage,
    WifiOnlyOutage,
    LocalOnly,
    BandSpecific,
    PartialOverlap,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CorrelatedIncident {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub kind: CorrelatedKind,
    pub detail: String,
    pub affected: Vec<String>,
    pub unaffected: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompareReport {
    pub tolerance_s: f64,
    pub network_matches: Vec<PairMatch>,
    pub clock_warnings: Vec<String>,
    pub clock_warnings_msg: Vec<Msg>,
    pub sessions: Vec<SessionRow>,
    pub overlap_hours: f64,
    pub correlated: Vec<CorrelatedIncident>,
    pub findings: Vec<String>,
    pub findings_msg: Vec<Msg>,
    /// UTC offset (s) of the first session; the Markdown report shows times in it.
    #[serde(skip)]
    pub tz_offset_s: i32,
}

impl CompareReport {
    /// The time zone of the Markdown times (UTC when the first session has none).
    fn tz(&self) -> FixedOffset {
        FixedOffset::east_opt(self.tz_offset_s).unwrap_or_else(crate::analyze::utc)
    }
    fn say(&mut self, m: Msg) {
        self.findings.push(m.text.clone());
        self.findings_msg.push(m);
    }
    fn warn_clock(&mut self, m: Msg) {
        self.clock_warnings.push(m.text.clone());
        self.clock_warnings_msg.push(m);
    }
}

pub fn compare(sessions: Vec<SessionResult>, opts: &CompareOpts) -> CompareReport {
    let tz_offset_s = crate::analyze::session_tz(sessions.first().and_then(|s| s.meta.as_ref())).local_minus_utc();
    let mut rep = CompareReport { tolerance_s: opts.tolerance_s, tz_offset_s, ..Default::default() };
    if sessions.is_empty() {
        return rep;
    }

    // 1. Pairwise network fingerprint matches.
    for i in 0..sessions.len() {
        for j in (i + 1)..sessions.len() {
            let (mk, reason) = match_networks(&sessions[i].network, &sessions[j].network);
            rep.network_matches.push(PairMatch {
                a: sessions[i].label.clone(),
                b: sessions[j].label.clone(),
                match_kind: mk,
                reason: reason.text.clone(),
                reason_msg: reason,
            });
        }
    }

    // 2. Clock warnings.
    for s in &sessions {
        if s.clock_synced == Some(false) {
            rep.warn_clock(crate::msg!(
                "cw_ntp",
                "{label}: clock was NOT NTP-synchronized; concurrent overlap alignment may drift beyond ±{tol}s",
                label = s.label,
                tol = format!("{:.0}", opts.tolerance_s)
            ));
        }
        if s.clock_jumps > 0 {
            rep.warn_clock(crate::msg!(
                "cw_jumps",
                "{label}: recorded {n} clock jump(s) during the session",
                label = s.label,
                n = s.clock_jumps
            ));
        }
    }

    // 3. Per-session rows & band metadata.
    let mut session_bands: Vec<BTreeSet<String>> = Vec::with_capacity(sessions.len());
    for s in &sessions {
        let primary = s
            .report
            .ifaces
            .iter()
            .filter(|i| i.ticks > 0)
            .max_by_key(|i| (i.role == Some(IfaceRole::Wifi), i.ticks))
            .or_else(|| s.report.ifaces.first());
        let mut bands = BTreeSet::new();
        for i in &s.report.ifaces {
            for b in &i.bands {
                bands.insert(b.band.clone());
            }
        }
        session_bands.push(bands.clone());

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
        rep.sessions.push(SessionRow {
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
            rf: None,
        });
    }

    // 4. Overlap duration where >= 2 sessions were active simultaneously.
    rep.overlap_hours = total_multi_observer_hours(&sessions);

    // 5. Cluster network-caused episodes (`Episode::is_network_caused`) across sessions within ±tolerance_s.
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

    let mut local_counts: BTreeMap<usize, u32> = BTreeMap::new();
    let mut shared_count = 0u32;
    let mut wifi_only_count = 0u32;
    let mut band_counts: BTreeMap<String, u32> = BTreeMap::new();
    for c in clusters {
        let aff_idx: BTreeSet<usize> = c.items.iter().map(|(i, _)| *i).collect();
        let active: Vec<usize> = sessions
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                if aff_idx.contains(&i) {
                    return Some(i);
                }
                let (Some(f), Some(t)) = (s.report.from, s.report.to) else { return None };
                let has_active_iface = s.report.ifaces.iter().any(|inf| inf.ticks > 0);
                let covered = f <= c.end + tol && t >= c.start - tol;
                let gapped = s.gaps.iter().any(|(gs, ge)| *gs < c.end + tol && *ge > c.start - tol);
                (has_active_iface && covered && !gapped).then_some(i)
            })
            .collect();
        if active.len() < 2 {
            continue;
        }
        let unaff_idx: Vec<usize> = active.iter().copied().filter(|i| !aff_idx.contains(i)).collect();
        let affected: Vec<String> = aff_idx.iter().map(|&i| sessions[i].label.clone()).collect();
        let unaffected: Vec<String> = unaff_idx.iter().map(|&i| sessions[i].label.clone()).collect();

        let aff_bands: BTreeSet<String> = c.items.iter().filter_map(|(_, ep)| ep.band.clone()).collect();
        let unaff_other_band = !aff_bands.is_empty() && unaff_idx.iter().any(|&i| session_bands[i].iter().any(|b| !aff_bands.contains(b)));

        let all_wifi = !c.items.is_empty() && c.items.iter().all(|(_, ep)| ep.role == IfaceRole::Wifi);
        let wired_stayed_up = c.items.iter().any(|(_, ep)| ep.cause == Some(Verdict::WifiProblem));

        let (kind, detail) = if unaff_idx.is_empty() && all_wifi && wired_stayed_up {
            wifi_only_count += 1;
            if aff_bands.len() == 1
                && let Some(b) = aff_bands.iter().next()
            {
                (
                    CorrelatedKind::WifiOnlyOutage,
                    format!(
                        "all {} active Wi-Fi observers failed on {b} while a co-located wired path stayed online (AP / Wi-Fi radio issue)",
                        active.len()
                    ),
                )
            } else {
                (
                    CorrelatedKind::WifiOnlyOutage,
                    format!(
                        "all {} active Wi-Fi observers failed while a co-located wired path stayed online (AP / Wi-Fi radio issue)",
                        active.len()
                    ),
                )
            }
        } else if unaff_idx.is_empty() {
            shared_count += 1;
            (CorrelatedKind::SharedOutage, format!("all {} active observers failed simultaneously (router / line / ISP)", active.len()))
        } else if aff_idx.len() == 1
            && let Some(&only) = aff_idx.iter().next()
        {
            *local_counts.entry(only).or_default() += 1;
            (
                CorrelatedKind::LocalOnly,
                format!("only {} failed while {} other observer(s) stayed online (local Wi-Fi)", sessions[only].label, unaff_idx.len()),
            )
        } else if aff_bands.len() == 1
            && unaff_other_band
            && let Some(b) = aff_bands.into_iter().next()
        {
            *band_counts.entry(b.clone()).or_default() += 1;
            (CorrelatedKind::BandSpecific, format!("only {b} observers failed while other band(s) stayed online"))
        } else {
            (CorrelatedKind::PartialOverlap, format!("{} of {} active observers failed", aff_idx.len(), active.len()))
        };
        rep.correlated.push(CorrelatedIncident { start: c.start, end: c.end, kind, detail, affected, unaffected });
    }

    // 6. Plain-language findings.
    if !rep.network_matches.is_empty() {
        let all_same = rep.network_matches.iter().all(|m| matches!(m.match_kind, NetworkMatch::Same | NetworkMatch::Likely));
        let any_diff = rep.network_matches.iter().any(|m| m.match_kind == NetworkMatch::Different);
        if any_diff {
            let diffs: Vec<String> = rep
                .network_matches
                .iter()
                .filter(|m| m.match_kind == NetworkMatch::Different)
                .map(|m| format!("{} vs {}: {}", m.a, m.b, m.reason))
                .collect();
            rep.say(crate::msg!("cf_diff_net", "Warning: sessions may be from DIFFERENT networks ({list}).", list = diffs.join("; ")));
        } else if all_same {
            let reason = rep.network_matches[0].reason.clone();
            rep.say(crate::msg!(
                "cf_same_net",
                "Network match confirmed across all {n} sessions ({reason}).",
                n = sessions.len(),
                reason = reason
            ));
        }
    }

    if rep.overlap_hours > 0.0 {
        let (h, tol) = (format!("{:.2}", rep.overlap_hours), format!("{:.1}", opts.tolerance_s));
        rep.say(crate::msg!(
            "cf_window",
            "Concurrent observation window (2+ points active at once): {h} h (clock tolerance ±{tol} s).",
            h = h,
            tol = tol
        ));
        if shared_count > 0 {
            rep.say(crate::msg!(
                "cf_shared",
                "{n} shared outage(s) hit every active observer at the same time — router, cable line, or ISP problem.",
                n = shared_count
            ));
        }
        if wifi_only_count > 0 {
            rep.say(crate::msg!("cf_wifi_only", "{n} Wi-Fi-only outage(s) hit every Wi-Fi observer while a co-located wired connection stayed online — router Wi-Fi / AP problem, not the upstream line.", n = wifi_only_count));
        }
        for (idx, count) in local_counts {
            rep.say(crate::msg!(
                "cf_local",
                "{label}: {n} local outage(s) happened while other active observer(s) stayed online — Wi-Fi issue at this point.",
                label = sessions[idx].label,
                n = count
            ));
        }
        for (band, count) in band_counts {
            rep.say(crate::msg!(
                "cf_band",
                "{band}: {n} band-specific outage(s) occurred while other frequency band(s) stayed online.",
                band = band,
                n = count
            ));
        }
    } else if sessions.len() >= 2 {
        rep.say(crate::msg!(
            "cf_no_overlap",
            "Sessions do not overlap in time — showing side-by-side comparison of rates and signal/speed."
        ));
    }

    if rep.sessions.len() >= 2 {
        let best = rep.sessions.iter().max_by(|a, b| a.availability_pct.total_cmp(&b.availability_pct));
        let worst = rep.sessions.iter().min_by(|a, b| a.availability_pct.total_cmp(&b.availability_pct));
        if let (Some(b), Some(w)) = (best, worst)
            && b.id != w.id
            && (b.availability_pct - w.availability_pct > 0.05 || w.outages_per_h > b.outages_per_h + 0.1)
        {
            let m = crate::msg!(
                "cf_best_worst",
                "Best vs worst point: {best} ({ba}% avail, {bo} outages/h) vs {worst} ({wa}% avail, {wo} outages/h).",
                best = b.label,
                ba = format!("{:.2}", b.availability_pct),
                bo = format!("{:.2}", b.outages_per_h),
                worst = w.label,
                wa = format!("{:.2}", w.availability_pct),
                wo = format!("{:.2}", w.outages_per_h)
            );
            rep.say(m);
        }
    }

    rep
}

fn total_multi_observer_hours(sessions: &[SessionResult]) -> f64 {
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

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

pub fn to_markdown(r: &CompareReport) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let lt = |t: DateTime<Utc>| t.with_timezone(&r.tz()).format("%Y-%m-%d %H:%M:%S").to_string();
    let _ = writeln!(s, "# linkwatch comparison report\n");
    if !r.clock_warnings.is_empty() {
        let _ = writeln!(s, "## Clock warnings\n");
        for w in &r.clock_warnings {
            let _ = writeln!(s, "- {w}");
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(s, "## Findings\n");
    for f in &r.findings {
        let _ = writeln!(s, "- {f}");
    }
    let _ = writeln!(s, "\n## Sessions\n");
    let _ = writeln!(
        s,
        "| session | iface | bands | hours | avail % | outages (/h) | micro (/h) | router RTT | net RTT | signal | speed | observer |\n|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for x in &r.sessions {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {:.1} | {:.2}% | {} ({:.2}) | {} ({:.2}) | {} | {} | {} | {} | {} |",
            cell(&x.label),
            x.iface,
            if x.bands.is_empty() { "-".into() } else { x.bands.join(",") },
            x.hours,
            x.availability_pct,
            x.outages,
            x.outages_per_h,
            x.micro_drops,
            x.micro_per_h,
            x.gw_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
            x.net_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
            x.signal_med.map_or("-".into(), |v| format!("{v:.0} dBm")),
            x.speed_med_mbps.map_or("-".into(), |v| format!("{v:.1} Mb/s")),
            x.observer_incidents,
        );
    }
    if !r.network_matches.is_empty() {
        let _ = writeln!(s, "\n## Network fingerprint checks\n");
        for m in &r.network_matches {
            let _ = writeln!(s, "- {} ↔ {}: {} ({})", m.a, m.b, crate::analyze::snake(&m.match_kind), m.reason);
        }
    }
    if !r.correlated.is_empty() {
        let _ = writeln!(s, "\n## Concurrent incidents (within ±{:.1} s)\n", r.tolerance_s);
        let _ = writeln!(s, "| start | end | kind | affected | unaffected | detail |\n|---|---|---|---|---|---|");
        for c in &r.correlated {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} |",
                lt(c.start),
                c.end.with_timezone(&r.tz()).format("%H:%M:%S"),
                crate::analyze::snake(&c.kind),
                cell(&c.affected.join(", ")),
                if c.unaffected.is_empty() { "-".into() } else { cell(&c.unaffected.join(", ")) },
                cell(&c.detail),
            );
        }
    }
    s
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;

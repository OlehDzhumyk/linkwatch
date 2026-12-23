//! Detectors over finished data: robust anomalies, repeating patterns, plain findings.

use super::engine::*;
use super::limits;
use super::*;

/// Minutes whose value deviates more than `z` robust sigmas, merged into intervals. A value below
/// `floor` is no anomaly; the usual value still comes from the whole series.
pub(super) fn robust_anomalies(
    iface: &str,
    metric: &str,
    series: &[(DateTime<Utc>, f64)],
    z: f64,
    sign: f64,
    floor: Option<f64>,
) -> Vec<Anomaly> {
    if series.len() < limits::ANOMALY_MIN_MINUTES {
        return vec![];
    }
    let Some(med) = median(series.iter().map(|(_, x)| *x)) else { return vec![] };
    let mad = median(series.iter().map(|(_, x)| (x - med).abs())).unwrap_or(0.0).max(limits::ANOMALY_MAD_FLOOR) * limits::MAD_TO_SIGMA;
    let mut out: Vec<Anomaly> = vec![];
    for (t, x) in series {
        if (x - med) / mad <= z || floor.is_some_and(|f| *x < f) {
            continue;
        }
        // Ignore tiny absolute deviations (e.g. 1 ms on a 1 ms baseline).
        if (x - med).abs() < limits::ANOMALY_MIN_DEVIATION {
            continue;
        }
        let shown = x * sign;
        match out.last_mut() {
            Some(a) if (*t - a.end).num_seconds() <= limits::ANOMALY_MERGE_GAP_S => {
                a.end = *t + Duration::seconds(limits::ANOMALY_BUCKET_S);
                if shown * sign > a.peak * sign {
                    a.peak = shown;
                }
            }
            _ => out.push(Anomaly {
                iface: iface.into(),
                metric: metric.into(),
                start: *t,
                end: *t + Duration::seconds(limits::ANOMALY_BUCKET_S),
                peak: shown,
                baseline: med * sign,
            }),
        }
    }
    out
}

pub(super) fn patterns(eps: &[Episode], micro: f64, tz: FixedOffset) -> Vec<Msg> {
    let mut out = vec![];
    let mut by_if: BTreeMap<&str, Vec<&Episode>> = BTreeMap::new();
    for e in eps {
        by_if.entry(e.iface.as_str()).or_default().push(e);
    }
    for (iface, es) in by_if {
        if es.len() >= limits::TIMER_MIN_EPISODES {
            let gaps: Vec<f64> = es.windows(2).map(|w| (w[1].start - w[0].start).num_seconds() as f64).collect();
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            let sd = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64).sqrt();
            if mean > limits::TIMER_MIN_PERIOD_S && sd / mean < limits::TIMER_MAX_SPREAD {
                out.push(crate::msg!(
                    "pt_timer",
                    "{iface}: drops repeat about every {min} min (±{sd} s) — looks like a timer (DHCP lease, scan, power save)",
                    iface = iface,
                    min = format!("{:.0}", mean / 60.0),
                    sd = format!("{sd:.0}")
                ));
            }
        }
        let mut hours = [0u32; 24];
        for e in es.iter().filter(|e| e.duration_s > micro) {
            hours[local_hour(e.start, tz) as usize] += 1;
        }
        let total: u32 = hours.iter().sum();
        if total >= limits::HOUR_PATTERN_MIN_OUTAGES
            && let Some((h, c)) = hours.iter().enumerate().max_by_key(|(_, c)| **c)
            && *c as f64 / total as f64 >= limits::HOUR_PATTERN_MIN_SHARE
        {
            out.push(crate::msg!(
                "pt_hour",
                "{iface}: {c} of {total} outages start between {h}:00 and {h}:59",
                iface = iface,
                c = c,
                total = total,
                h = format!("{h:02}")
            ));
        }
        let evening = es.iter().filter(|e| is_evening(e.start, tz)).count();
        if es.len() >= limits::EVENING_PATTERN_MIN_DROPS && evening as f64 / es.len() as f64 > limits::EVENING_PATTERN_SHARE {
            out.push(crate::msg!(
                "pt_evening",
                "{iface}: {n} of {total} drops happen in the evening (18–24), when everyone is online",
                iface = iface,
                n = evening,
                total = es.len()
            ));
        }
    }
    out
}

/// Whether the `Degraded` time of one interface is long enough to report: an unbroken run of at
/// least [`limits::DEGRADED_RUN_S`], or a share of at least [`limits::DEGRADED_SHARE_PCT`] of its
/// ticks that adds up to at least [`limits::DEGRADED_MIN_S`].
pub(super) fn degraded_is_finding(degraded_ticks: u64, ticks: u64, tick_s: f64, longest_s: f64) -> bool {
    if degraded_ticks == 0 || ticks == 0 {
        return false;
    }
    let share_pct = 100.0 * degraded_ticks as f64 / ticks as f64;
    let total_s = degraded_ticks as f64 * tick_s;
    longest_s >= limits::DEGRADED_RUN_S || (share_pct >= limits::DEGRADED_SHARE_PCT && total_s >= limits::DEGRADED_MIN_S)
}

fn opt1(v: Option<f64>) -> String {
    v.map_or("-".to_string(), |v| format!("{v:.1}"))
}

/// Other devices fill the channel: stalls on an idle link while it was busy, or a high busy and RX
/// share. An unknown RX share proves nothing, and the text does not show it.
fn airtime_finding(i: &IfaceReport) -> Option<Msg> {
    let (n, busy) = (i.wifi_airtime_congestion_stalls, opt0(i.busy_med));
    let shares_high = i.role == Some(IfaceRole::Wifi)
        && i.busy_med.is_some_and(|b| b > limits::BUSY_FINDING_PCT)
        && i.rx_busy_med.is_some_and(|rx| rx > limits::RX_BUSY_FINDING_PCT);
    if n < limits::AIRTIME_MIN_STALLS && !shares_high {
        return None;
    }
    let iface = i.iface.as_str();
    Some(match i.rx_busy_med {
        Some(rx) => crate::msg!(
            "f_airtime",
            "{iface}: Wi-Fi airtime saturation (median busy {busy}%, RX {rx}%, {n} stalls on idle local link) — other wireless devices are occupying the channel",
            iface = iface,
            busy = busy,
            rx = opt0(Some(rx)),
            n = n
        ),
        None => crate::msg!(
            "f_airtime_no_rx",
            "{iface}: Wi-Fi airtime saturation (median busy {busy}%, {n} stalls on idle local link) — other wireless devices are occupying the channel",
            iface = iface,
            busy = busy,
            n = n
        ),
    })
}

fn opt0(v: Option<f64>) -> String {
    v.map_or("-".to_string(), |v| format!("{v:.0}"))
}

pub(super) fn findings(r: &Report) -> Vec<Msg> {
    let mut f = session_findings(r);
    for i in r.ifaces.iter().filter(|i| i.measured()) {
        iface_summary_findings(r, i, &mut f);
        iface_wifi_findings(r, i, &mut f);
    }
    if let Some(rr) = &r.router {
        router_findings(rr, &mut f);
    }
    if let Some(lr) = &r.lan {
        lan_findings(lr, &mut f);
    }
    dns_server_findings(r, &mut f);
    tail_findings(r, &mut f);
    f
}

/// Interfaces that never measured, and the time resolution of the session.
fn session_findings(r: &Report) -> Vec<Msg> {
    use crate::msg;
    let mut f = vec![];
    for i in r.ifaces.iter().filter(|i| !i.measured()) {
        if i.not_read() {
            f.push(msg!("f_not_read", "{iface}: not measured, the state of this path could not be read", iface = i.iface));
        } else if i.never_had_link() {
            f.push(msg!("f_never_link", "{iface}: never had link during this session (not connected)", iface = i.iface));
        } else {
            f.push(msg!(
                "f_no_addr",
                "{iface}: had link but never an address with a gateway (no DHCP or no default route)",
                iface = i.iface
            ));
        }
        coverage_finding(i, &mut f);
        median_speed_finding(i, &mut f);
    }
    if r.tick_s > limits::RESOLUTION_NOTE_TICK_S {
        f.push(msg!(
            "f_resolution",
            "Time resolution: one probe every {s} s; drops shorter than that can be missed.",
            s = format!("{:.1}", r.tick_s)
        ));
    }
    f
}

/// The coverage line of a path with enough not-measured time (task 0470); it replaces the old
/// count of ticks without link (`f_no_link`).
fn coverage_finding(i: &IfaceReport, f: &mut Vec<Msg>) {
    if i.coverage.needs_note() {
        f.push(super::coverage_msg(&i.iface, &i.coverage));
    }
}

/// The median download speed of a path with the number of the tests behind it (task 0200). A path
/// without a test that gave a speed has no line: "no test" is not "slow".
fn median_speed_finding(i: &IfaceReport, f: &mut Vec<Msg>) {
    use crate::msg;
    let iface = i.iface.as_str();
    if let Some(all) = i.speed_med_mbps {
        let mbps = format!("{all:.1}");
        f.push(if i.speed_tests == 1 {
            msg!("f_speed_one", "{iface}: download speed {mbps} Mbit/s (one speed test)", iface = iface, mbps = mbps)
        } else {
            msg!(
                "f_speed",
                "{iface}: download speed {mbps} Mbit/s (median of {n} speed tests)",
                iface = iface,
                mbps = mbps,
                n = i.speed_tests
            )
        });
    }
}

/// The evening speed of a measured path when it is much lower than its median.
fn evening_speed_finding(i: &IfaceReport, f: &mut Vec<Msg>) {
    use crate::msg;
    let iface = i.iface.as_str();
    // A Wi-Fi test measures the radio too: only a cable shows the line (task 0541).
    if let (Some(all), Some(peak)) = (i.speed_med_mbps, i.speed_peak_med_mbps)
        && i.role != Some(IfaceRole::Wifi)
        && peak < all * limits::EVENING_SPEED_RATIO
    {
        f.push(msg!(
            "f_evening_speed",
            "{iface}: evening speed {peak} Mbit/s vs {all} overall — the line is congested in the evening",
            iface = iface,
            peak = format!("{peak:.0}"),
            all = format!("{all:.0}")
        ));
    }
}

/// Availability line, speed, busy channel, stalls, degraded time, reconnects, bufferbloat.
fn iface_summary_findings(r: &Report, i: &IfaceReport, f: &mut Vec<Msg>) {
    use crate::msg;
    let iface = i.iface.as_str();
    coverage_finding(i, f);
    let role = i.role.map(|r| format!("{r:?}")).unwrap_or_default().to_lowercase();
    if let Some(s) = i.signal_med {
        f.push(msg!("f_iface_sig",
            "{iface} ({role}): available {avail}%, {ep} outages, {micro} micro-drops, longest {longest}s, router RTT {gw} ms, internet RTT {net} ms, signal {sig} dBm",
            iface = iface, role = role, avail = format!("{:.3}", i.availability_pct), ep = i.episodes, micro = i.micro_drops,
            longest = format!("{:.0}", i.longest_s), gw = opt1(i.gw_rtt_med), net = opt1(i.net_rtt_med), sig = crate::verdict::printed_dbm(s)));
    } else {
        f.push(msg!("f_iface",
            "{iface} ({role}): available {avail}%, {ep} outages, {micro} micro-drops, longest {longest}s, router RTT {gw} ms, internet RTT {net} ms",
            iface = iface, role = role, avail = format!("{:.3}", i.availability_pct), ep = i.episodes, micro = i.micro_drops,
            longest = format!("{:.0}", i.longest_s), gw = opt1(i.gw_rtt_med), net = opt1(i.net_rtt_med)));
    }
    median_speed_finding(i, f);
    evening_speed_finding(i, f);
    if let Some(b) = i.busy_med
        && b > limits::BUSY_FINDING_PCT
    {
        f.push(msg!(
            "f_busy",
            "{iface}: channel busy {b}% of the time (median) — strong co-channel interference",
            iface = iface,
            b = format!("{b:.0}")
        ));
    }
    if i.stalls > 0 {
        f.push(msg!(
            "f_stalls",
            "{iface}: {n} stalls (path answered, but very late: router > 200 ms or internet > 500 ms) — felt as freezes",
            iface = iface,
            n = i.stalls
        ));
    }
    if degraded_is_finding(i.degraded_ticks, i.ticks, r.tick_s, i.degraded_longest_s) {
        let total_s = i.degraded_ticks as f64 * r.tick_s;
        f.push(msg!("f_degraded",
            "{iface}: degraded (loss or high latency, but not down) for {pct}% of the time ({total} min in total, longest run {run} min) — a quality problem, not an outage",
            iface = iface, pct = format!("{:.0}", 100.0 * i.degraded_ticks as f64 / i.ticks.max(1) as f64),
            total = format!("{:.0}", total_s / 60.0), run = format!("{:.0}", i.degraded_longest_s / 60.0)));
    }
    if i.reconnects > 0 {
        f.push(msg!(
            "f_reconnects",
            "{iface}: re-associated to the same access point {n} times (short disconnects)",
            iface = iface,
            n = i.reconnects
        ));
    }
    if let (Some(idle), Some(load)) = (i.net_rtt_med, i.loaded_net_rtt_med)
        && load > idle + limits::BUFFERBLOAT_RTT_RISE_MS
    {
        f.push(msg!(
            "f_bufferbloat",
            "{iface}: internet RTT {load} ms during speed tests vs {idle} ms idle — latency under load (bufferbloat)",
            iface = iface,
            load = format!("{load:.0}"),
            idle = format!("{idle:.0}")
        ));
    }
}

/// Roaming, retries, TX failures, bands, airtime and evening latency of one interface.
fn iface_wifi_findings(r: &Report, i: &IfaceReport, f: &mut Vec<Msg>) {
    use crate::msg;
    let iface = i.iface.as_str();
    let roam_eps = r
        .episodes
        .iter()
        .filter(|e| e.iface == i.iface && e.is_network_caused() && e.context_msg.iter().any(|c| c.code == "c_roam"))
        .count();
    if roam_eps > 0 {
        f.push(msg!(
            "f_roam_outages",
            "{iface}: {n} outage(s) happened while the client roamed between access points — check booster/AP handover",
            iface = iface,
            n = roam_eps
        ));
    }
    if i.roams > limits::ROAMS_FINDING_ABOVE {
        f.push(msg!(
            "f_roams",
            "{iface}: switched access point {n} times — a booster with the same name may be pulling the client",
            iface = iface,
            n = i.roams
        ));
    }
    if let Some(rr) = i.retry_rate_per_min
        && crate::limits::is_high_retry_rate(rr)
    {
        f.push(msg!(
            "f_retries",
            "{iface}: high Wi-Fi retries ({rate}/min) — co-channel interference or weak link",
            iface = iface,
            rate = format!("{rr:.0}")
        ));
    }
    if i.tx_failed_total > 0 || i.beacon_loss_total > 0 {
        f.push(msg!(
            "f_tx_failed",
            "{iface}: {tx} failed TX frames, {bl} beacon losses",
            iface = iface,
            tx = i.tx_failed_total,
            bl = i.beacon_loss_total
        ));
    }
    if i.bands.len() >= 2 {
        let parts: Vec<String> = i.bands.iter().map(|b| format!("{} ({:.2}%, {})", b.band, b.availability_pct, b.episodes)).collect();
        f.push(msg!(
            "f_bands",
            "{iface}: per-band Wi-Fi comparison (availability, outages): {list}",
            iface = iface,
            list = parts.join(" vs ")
        ));
    }
    f.extend(airtime_finding(i));
    f.extend(busy::finding::messages(iface, &i.busy_times, r.tz()));
    if let (Some(peak), Some(off)) = (i.peak_net_rtt_p95, i.offpeak_net_rtt_p95)
        && peak >= off * limits::EVENING_RTT_RATIO
        && peak >= off + limits::EVENING_RTT_RISE_MS
        && i.gw_rtt_med.is_some_and(|g| g < limits::EVENING_RTT_MAX_GW_MS)
    {
        f.push(msg!("f_evening_rtt",
            "{iface}: evening internet RTT p95 spikes to {peak} ms vs {off} ms off-peak while router RTT stays low ({gw} ms) — shared-line/ISP congestion rather than a local router fault",
            iface = iface, peak = format!("{peak:.0}"), off = format!("{off:.0}"), gw = format!("{:.1}", i.gw_rtt_med.unwrap_or(0.0))));
    }
}

fn router_findings(rr: &RouterReport, f: &mut Vec<Msg>) {
    use crate::msg;
    if rr.uptime_resets > 0 || rr.wan_down_samples > 0 {
        f.push(msg!(
            "f_router_resets",
            "Router telemetry: {resets} WAN uptime reset(s), {down} non-connected WAN sample(s) (out of {n} polls).",
            resets = rr.uptime_resets,
            down = rr.wan_down_samples,
            n = rr.samples
        ));
    }
    if let Some(p95) = rr.wan_rx_mbps_p95 {
        f.push(msg!(
            "f_wan_tput",
            "Router WAN throughput (whole network): median {med} Mbit/s, p95 {p95} Mbit/s, link {cap} Mbit/s.",
            med = format!("{:.1}", rr.wan_rx_mbps_med.unwrap_or(0.0)),
            p95 = format!("{p95:.1}"),
            cap = opt0(rr.link_down_mbps)
        ));
    } else if rr.bytes_saturated
        && let (Some(rxp), Some(txp)) = (rr.wan_rx_pps_p95, rr.wan_tx_pps_p95)
    {
        f.push(msg!(
            "f_wan_pps",
            "Router WAN packet rate (byte counter clamped at 32-bit MAX): p95 {rx} pkt/s down, {tx} pkt/s up.",
            rx = format!("{rxp:.0}"),
            tx = format!("{txp:.0}")
        ));
    }
}

fn lan_findings(lr: &LanReport, f: &mut Vec<Msg>) {
    use crate::msg;
    if let Some(med) = lr.arp_alive_med {
        f.push(msg!(
            "f_lan",
            "Active LAN devices: median {med}, peak {peak}, distinct seen {seen} (across {n} sweep(s)).",
            med = format!("{med:.0}"),
            peak = lr.arp_alive_max.unwrap_or(0),
            seen = lr.unique_seen_max.unwrap_or(0),
            n = lr.samples
        ));
    }
    if let (Some(peak), Some(off)) = (lr.peak_arp_alive_med, lr.offpeak_arp_alive_med)
        && peak >= off * limits::LAN_EVENING_RATIO
        && peak >= off + limits::LAN_EVENING_RISE
    {
        f.push(msg!("f_lan_evening", "Evening client count increases (median {peak} active LAN devices vs {off} off-peak) — more local devices share the router/channel.",
            peak = format!("{peak:.0}"), off = format!("{off:.0}")));
    }
}

/// A DNS server that answered no query while another server answered (task 0370). It names the
/// server and changes nothing else: no verdict, episode or incident reads it. A server that
/// answered once is not named.
fn dns_server_findings(r: &Report, f: &mut Vec<Msg>) {
    if r.dns_servers.values().all(|c| c.answers == 0) {
        return;
    }
    let dead = r.dns_servers.iter().filter(|(_, c)| c.answers == 0 && c.queries >= crate::limits::MIN_DNS_SERVER_QUERIES);
    for (server, c) in dead {
        f.push(crate::msg!(
            "f_dns_server_dead",
            "DNS server {server} answered none of {n} queries, while another DNS server answered",
            server = server,
            n = c.queries
        ));
    }
}

/// Observer, security, incident totals and excluded incidents.
fn tail_findings(r: &Report, f: &mut Vec<Msg>) {
    use crate::msg;
    for o in &r.observer_findings_msg {
        let mut m = o.clone();
        m.text = format!("Observer: {}", o.text);
        f.push(m);
    }
    if !r.security_events.is_empty() {
        f.push(msg!("f_security", "Security: {n} event(s) detected (see Security events section).", n = r.security_events.len()));
    }
    let total: u32 = r.incidents.values().sum();
    if total > 0 {
        let g = |k: &str| r.incidents.get(k).copied().unwrap_or(0);
        f.push(msg!("f_incidents",
            "Of {total} network incidents (outages and micro-drops, merged across interfaces): {wifi} only on Wi-Fi (cable fine), {wired} only on cable, {router} router, {line} line/ISP, {inet} internet beyond the ISP, {upstream} beyond the router (line or internet unknown), {dns} DNS, {mixed} paths failing at different points, {single} not comparable (one path only), {unclear} unclear.",
            total = total, wifi = g("wifi_problem"), wired = g("wired_problem"), router = g("router_problem"), line = g("line_problem"),
            inet = g("internet_problem"), upstream = g("upstream_problem"), dns = g("dns"), mixed = g("mixed"), single = g("single_path"), unclear = g("unknown") + g("all_ok")));
    }
    if let Some(n) = r.incidents.get("router_or_beyond") {
        f.push(msg!(
            "f_router_or_beyond",
            "In {n} of these network incidents no path proves that the router answered through the whole outage: the router and the connection behind it are not separated for them.",
            n = n
        ));
    }
    if r.inconclusive_incidents > 0 {
        f.push(msg!(
            "f_inconclusive_incidents",
            "{n} incident(s) could not be attributed: a condition hid the element they would blame (see the limits listed in the report). They are not counted as network incidents.",
            n = r.inconclusive_incidents
        ));
    }
    if r.load_incidents > 0 {
        f.push(msg!(
            "f_load_incidents",
            "{n} short incident(s) occurred during the monitor's own speed test and are excluded from unprovoked network outages.",
            n = r.load_incidents
        ));
    }
}

#[cfg(test)]
#[path = "detect_tests.rs"]
mod tests;

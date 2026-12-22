//! Markdown rendering of a report.

use super::*;

/// Markdown table cells must not contain `|` or line breaks.
pub(super) fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// Markdown rendering for people and for handing to an assistant.
pub fn to_markdown(r: &Report) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    title(&mut s, r);
    let _ = writeln!(s, "## Findings\n");
    for x in &r.findings {
        let _ = writeln!(s, "- {x}");
    }
    if !r.patterns.is_empty() {
        let _ = writeln!(s, "\n## Patterns\n");
        for x in &r.patterns {
            let _ = writeln!(s, "- {x}");
        }
    }
    let _ = write!(s, "\n{}", super::coverage::md_section(r));
    bands_section(&mut s, r);
    outages_section(&mut s, r);
    observer_section(&mut s, r);
    limits_and_security_section(&mut s, r);
    hourly_section(&mut s, r);
    anomalies_section(&mut s, r);
    router_section(&mut s, r);
    lan_section(&mut s, r);
    if !r.monitor_gaps.is_empty() {
        let _ = writeln!(s, "\n## Monitor gaps (data missing)\n");
        for x in &r.monitor_gaps {
            let _ = writeln!(s, "- {x}");
        }
    }
    s
}

/// The per-band Wi-Fi table, when a path has bands.
fn bands_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    if r.ifaces.iter().any(|i| !i.bands.is_empty()) {
        let _ = writeln!(s, "\n## Per-band Wi-Fi breakdown\n");
        let _ = writeln!(
            s,
            "| iface | band | avail % | outages | micro | router RTT | internet RTT | signal | channels |\n|---|---|---|---|---|---|---|---|---|"
        );
        for i in &r.ifaces {
            for b in &i.bands {
                let chs =
                    if b.channels.is_empty() { "-".into() } else { b.channels.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",") };
                let _ = writeln!(
                    s,
                    "| {} | {} | {:.3}% | {} | {} | {} | {} | {} | {} |",
                    i.iface,
                    b.band,
                    b.availability_pct,
                    b.episodes,
                    b.micro_drops,
                    b.gw_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
                    b.net_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
                    b.signal_med.map_or("-".into(), |v| format!("{} dBm", crate::verdict::printed_dbm(v))),
                    chs,
                );
            }
        }
    }
}

/// The outages longer than a micro-drop (at most 200).
fn outages_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    let lt = |t: DateTime<Utc>| t.with_timezone(&r.tz()).format("%Y-%m-%d %H:%M:%S").to_string();
    let _ = writeln!(s, "\n## Outages (longer than micro-drops)\n");
    // ADR 0013 D4 rule 3: the list starts at the kept data; an outage cut there began before it.
    if let Some(from) = r.kept_from {
        let _ = writeln!(s, "Incidents from {}; older data is not in this report.\n", lt(from));
    }
    // The session loader marks each cut episode with this blind (ADR 0013 D4 rule 1).
    let cut = |e: &Episode| e.finding.blinded.iter().any(|b| b.msg.code == super::BLIND_DATA_KEPT_FROM);
    let start = |e: &Episode| if cut(e) { format!("before {}", lt(e.start)) } else { lt(e.start) };
    let _ = writeln!(s, "| start | iface | duration | state | cause | origin | attribution | context |\n|---|---|---|---|---|---|---|---|");
    for e in r.episodes.iter().filter(|e| e.duration_s > r.micro_max_s).take(200) {
        let _ = writeln!(
            s,
            "| {} | {} | {}{:.0}s | {} | {} | {} | {} | {} |",
            start(e),
            e.iface,
            if cut(e) { ">= " } else { "" },
            e.duration_s,
            state_cell(e),
            snake(&e.cause),
            snake(&e.origin),
            attribution_cell(&e.finding),
            cell(&context_cell(e))
        );
    }
}

/// The context of an outage row. A layer that one path named alone first says that the router
/// itself is not excluded (`Episode::is_one_path_layer`, ADR 0010), as the support pack row does.
fn context_cell(e: &Episode) -> String {
    let caveat = e.is_one_path_layer().then_some(crate::verdict::ROUTER_NOT_EXCLUDED);
    caveat.into_iter().chain(e.context.iter().map(String::as_str)).collect::<Vec<_>>().join("; ")
}

/// Observer trust and observer findings.
fn observer_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    let trust = &r.observer_trust;
    if !r.observer_findings.is_empty() || trust.level != TrustLevel::Clean {
        let _ = writeln!(s, "\n## Observer health\n");
        let level = match trust.level {
            TrustLevel::Clean => "clean",
            TrustLevel::Caution => "caution",
            TrustLevel::Polluted => "polluted",
        };
        let _ = writeln!(s, "Observer trust: **{level}**\n");
        for x in &trust.reasons {
            let _ = writeln!(s, "- {}", x.text);
        }
        if !trust.reasons.is_empty() && !r.observer_findings.is_empty() {
            let _ = writeln!(s);
        }
        for x in &r.observer_findings {
            let _ = writeln!(s, "- {x}");
        }
    }
}

/// Session-wide limits and security events (at most 200).
fn limits_and_security_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    let coverage = coverage_limits(r);
    if !r.session_blinds.is_empty() || !coverage.is_empty() {
        let _ = writeln!(s, "\n## Session-wide limits\n");
        for m in r.session_blinds.iter().map(|b| &b.msg).chain(&coverage) {
            let _ = writeln!(s, "- {}", m.text);
        }
    }
    if !r.security_events.is_empty() {
        let _ = writeln!(s, "\n## Security events\n");
        for x in r.security_events.iter().take(200) {
            let _ = writeln!(s, "- {x}");
        }
        if r.security_events.len() > 200 {
            let _ = writeln!(s, "- … ({} additional security events omitted)", r.security_events.len() - 200);
        }
    }
}

/// The hourly profile of each path that has hour rows. A path that never had link has none; the
/// findings say so (task 0199).
fn hourly_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    for i in r.ifaces.iter().filter(|i| !i.hours.is_empty()) {
        let _ = writeln!(s, "\n## Hourly profile: {}\n", i.iface);
        let _ = writeln!(s, "| hour | loss % | router RTT med/p95 | internet RTT med/p95 | outages | micro |\n|---|---|---|---|---|---|");
        for h in &i.hours {
            let f = |v: Option<f64>| v.map_or("-".to_string(), |x| format!("{x:.1}"));
            let _ = writeln!(
                s,
                "| {:02} | {:.3} | {}/{} | {}/{} | {} | {} |",
                h.hour,
                h.loss_pct,
                f(h.gw_rtt_med),
                f(h.gw_rtt_p95),
                f(h.net_rtt_med),
                f(h.net_rtt_p95),
                h.episodes,
                h.micro_drops
            );
        }
    }
}

/// Router log matches and router telemetry.
fn router_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    if !r.router_log_matches.is_empty() {
        let _ = writeln!(s, "\n## Router log\n");
        for x in &r.router_log_matches {
            let _ = writeln!(s, "- {x}");
        }
    }
    if let Some(rr) = &r.router {
        let _ = writeln!(s, "\n## Router telemetry\n");
        let _ = writeln!(
            s,
            "- Model: {}, samples: {}, WAN resets: {}, non-connected polls: {}",
            rr.model.as_deref().unwrap_or("unknown"),
            rr.samples,
            rr.uptime_resets,
            rr.wan_down_samples
        );
        if let (Some(m), Some(p)) = (rr.wan_rx_mbps_med, rr.wan_rx_mbps_p95) {
            let _ = writeln!(s, "- WAN throughput: median {m:.1} Mbit/s, p95 {p:.1} Mbit/s");
        } else if let (Some(rxp), Some(txp)) = (rr.wan_rx_pps_p95, rr.wan_tx_pps_p95) {
            let _ = writeln!(s, "- WAN packet rate: p95 {rxp:.0} pkt/s down, {txp:.0} pkt/s up");
        }
    }
}

/// The LAN device sweep summary.
fn lan_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    if let Some(lr) = &r.lan {
        let _ = writeln!(s, "\n## LAN devices\n");
        let _ = writeln!(
            s,
            "- Sweeps: {}, active (ARP) median {}, max {}, ping-alive median {}, distinct seen {}",
            lr.samples,
            lr.arp_alive_med.map_or("-".into(), |v| format!("{v:.0}")),
            lr.arp_alive_max.map_or("-".into(), |v| v.to_string()),
            lr.ping_alive_med.map_or("-".into(), |v| format!("{v:.0}")),
            lr.unique_seen_max.map_or("-".into(), |v| v.to_string()),
        );
        if let (Some(peak), Some(off)) = (lr.peak_arp_alive_med, lr.offpeak_arp_alive_med) {
            let _ = writeln!(s, "- Evening (18–24) median {peak:.0} vs off-peak {off:.0}");
        }
    }
}

/// The anomaly list. A cut says how many periods it leaves out, so no reader takes the list for
/// the whole session.
fn anomalies_section(s: &mut String, r: &Report) {
    use std::fmt::Write;
    if r.anomalies.is_empty() {
        return;
    }
    let lt = |t: DateTime<Utc>| t.with_timezone(&r.tz()).format("%Y-%m-%d %H:%M:%S").to_string();
    let _ = writeln!(s, "\n## Anomalous periods\n");
    let shown = listed_anomalies(&r.anomalies);
    for a in &shown {
        let _ = writeln!(
            s,
            "- {} {} {}–{}: peak {:.1}, usual {:.1}",
            a.iface,
            a.metric,
            lt(a.start),
            a.end.with_timezone(&r.tz()).format("%H:%M"),
            a.peak,
            a.baseline
        );
    }
    let left_out = r.anomalies.len() - shown.len();
    if left_out > 0 {
        let limit = super::limits::MARKDOWN_ANOMALY_LINES;
        let noun = if left_out == 1 { "anomaly" } else { "anomalies" };
        let _ = writeln!(s, "- … {left_out} more {noun} not shown (the longest {limit} are listed)");
    }
}

/// The anomalies the list prints, in their order in the report. Over the limit, the longest
/// ones are kept; of equal length, the earlier start wins.
fn listed_anomalies(all: &[Anomaly]) -> Vec<&Anomaly> {
    let limit = super::limits::MARKDOWN_ANOMALY_LINES;
    if all.len() <= limit {
        return all.iter().collect();
    }
    let len = |a: &Anomaly| a.end - a.start;
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&x, &y| len(&all[y]).cmp(&len(&all[x])).then(all[x].start.cmp(&all[y].start)));
    let mut keep = order[..limit].to_vec();
    keep.sort_unstable();
    keep.into_iter().map(|i| &all[i]).collect()
}

/// The title, the period and the headline: what a person reads first. A report without a live
/// verdict, so `verdict::headline` says nothing about "right now".
fn title(s: &mut String, r: &Report) {
    use std::fmt::Write;
    let lt = |t: DateTime<Utc>| t.with_timezone(&r.tz()).format("%Y-%m-%d %H:%M:%S");
    let _ = writeln!(s, "# linkwatch report\n");
    if let (Some(a), Some(b)) = (r.from, r.to) {
        let _ = writeln!(s, "Period: {} – {} ({:.1} h, times in {})\n", lt(a), lt(b), r.hours, zone_label(r.tz()));
    }
    let _ = writeln!(s, "{}\n", crate::verdict::headline(r, None).text);
}

/// The serde name of a unit enum value (`lan_down`, `wifi_problem`), as in the JSON report.
/// Markdown must not print Rust `Debug` names.
pub(crate) fn snake<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|x| x.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The state cell of an outage row: `isp_down`, or `isp_down (started as lan_down)` when the first
/// bad state of the episode differs from the state that names it.
fn state_cell(e: &Episode) -> String {
    if e.onset_state == e.state || e.onset_state == PathState::Unknown {
        snake(&e.state)
    } else {
        format!("{} (started as {})", snake(&e.state), snake(&e.onset_state))
    }
}

/// One table cell: `host_and_network (host 5 s)`, `observer_confirmed`, `network (high)`, plus the first network cause.
fn attribution_cell(f: &attribution::Finding) -> String {
    use attribution::Attribution as A;
    let mut out = snake(&f.attribution);
    match f.attribution {
        A::HostAndNetwork => out.push_str(&format!(" (host {:.0} s)", f.host_s)),
        A::Network | A::NetworkDespiteHost | A::Inconclusive => out.push_str(&format!(" ({})", snake(&f.confidence))),
        A::ObserverLikely | A::ObserverConfirmed => {}
    }
    if let Some(c) = f.network_causes.first() {
        out.push_str(&format!("; {}", snake(c)));
    }
    out
}

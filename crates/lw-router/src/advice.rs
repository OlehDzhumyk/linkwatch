//! Pure rule-based configuration and security advisor: turns live Wi-Fi, scan, host,
//! and router diagnostics into concrete, actionable recommendations.

use super::RouterAudit;
use chrono::{DateTime, Utc};
use lw_live::LiveSnapshot;
use lw_model::limits::{WEAK_SIGNAL_DBM, is_weak_signal};
use lw_model::{Verdict, freq_to_channel};
use serde::Serialize;
use std::collections::BTreeMap;

/// Limits of the advisor only. An advisor item is a hint about the settings at this moment, not a
/// finding about a recorded outage, so these values are not those of the analyzer.
mod limits {
    /// A channel busy more than this share of the time gets a "try another channel" hint. Lower
    /// than the 70 % of the attribution: that one says that a drop cannot be judged, this one only
    /// offers a channel that the scan shows as cleaner. Engineering estimate.
    pub const BUSY_CHANNEL_PCT: f64 = 60.0;
    /// Internet RTT above this while the WAN carries traffic suggests bufferbloat. An absolute
    /// value, because the live snapshot has no idle RTT; the analyzer compares the RTT during
    /// speed tests with the idle RTT of the session. Engineering estimate.
    pub const BUFFERBLOAT_RTT_MS: f64 = 80.0;
}

fn args(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect()
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AdviceItem {
    pub id: String,
    /// Stable message code for translation (`advice.<code>.title|evidence|rec` in the UI);
    /// `title`, `evidence` and `recommendation` are the English fallback.
    pub code: String,
    /// Values for the message placeholders, e.g. `{"iface": "wlan0", "dbm": "-79"}`.
    pub args: BTreeMap<String, String>,
    /// "critical" | "warn" | "info" | "ok"
    pub severity: String,
    /// "network" | "wifi" | "security" | "router" | "observer"
    pub category: String,
    pub title: String,
    pub evidence: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AdviceResponse {
    pub generated_at: DateTime<Utc>,
    pub items: Vec<AdviceItem>,
}

fn cleanest_channel(snap: &LiveSnapshot, iface: &str, band_5: bool, current_ch: Option<u32>) -> Option<(u32, usize)> {
    let report = snap.last_scan.get(iface)?;
    let candidates: &[u32] = if band_5 { &[36, 40, 44, 48, 149, 153, 157, 161] } else { &[1, 6, 11] };
    let mut best: Option<(u32, i32, usize)> = None;
    for &cand in candidates {
        let mut weight = 0i32;
        let mut count = 0usize;
        for b in &report.bss {
            if b.associated {
                continue;
            }
            let Some(bch) = b.channel.or_else(|| freq_to_channel(b.freq_mhz)) else { continue };
            let overlap = if band_5 { bch == cand } else { cand.abs_diff(bch) <= 4 };
            if overlap {
                count += 1;
                let sig = b.signal_dbm.unwrap_or(-90.0).clamp(-95.0, -25.0);
                weight += (100.0 + sig) as i32;
            }
        }
        let better = match best {
            None => true,
            Some((b_ch, b_w, _)) => weight < b_w || (weight == b_w && Some(cand) == current_ch && b_ch != cand),
        };
        if better {
            best = Some((cand, weight, count));
        }
    }
    best.map(|(c, _, n)| (c, n))
}

fn weak_signal_item(name: &str, s: i32) -> AdviceItem {
    let limit = WEAK_SIGNAL_DBM.to_string().replace('-', "−");
    AdviceItem {
        id: format!("wifi_weak_{name}"),
        code: "wifi_weak".into(),
        args: args(&[("iface", name.to_string()), ("dbm", s.to_string())]),
        severity: "warn".into(),
        category: "wifi".into(),
        title: format!("{name}: weak Wi-Fi signal ({s} dBm)"),
        evidence: format!("Average RSSI is {s} dBm (at or below the {limit} dBm weak limit)"),
        recommendation:
            "Move closer, use a wired AP/mesh node if drops isolate to Wi-Fi, or move the router clear of concrete walls and bathrooms."
                .into(),
    }
}

pub fn evaluate(snap: &LiveSnapshot, audit: Option<&RouterAudit>) -> AdviceResponse {
    let mut items: Vec<AdviceItem> = Vec::new();

    for (name, st) in &snap.ifaces {
        if let Some(w) = &st.wifi
            && w.connected
        {
            let sig = w.signal_avg_dbm.or(w.signal_dbm);
            let ch = w.channel.or_else(|| w.freq_mhz.and_then(freq_to_channel));
            let is_24 = w.freq_mhz.is_some_and(|f| (2400..=2500).contains(&f));
            let is_5 = w.freq_mhz.is_some_and(|f| (4900..=5924).contains(&f));

            if let Some(s) = sig
                && is_weak_signal(f64::from(s))
            {
                items.push(weak_signal_item(name, s));
            }

            if w.power_save == Some(true) {
                items.push(AdviceItem {
                    id: format!("wifi_ps_{name}"),
                    code: "wifi_ps".into(),
                    args: args(&[("iface", name.to_string())]),
                    severity: "warn".into(),
                    category: "wifi".into(),
                    title: format!("{name}: Wi-Fi power save is ON"),
                    evidence: "power_save enabled in nl80211 interface state".into(),
                    recommendation: format!(
                        "Disable Wi-Fi power saving (`iw dev {name} set power_save off`) to prevent periodic 10–100 ms jitter spikes."
                    ),
                });
            }

            if is_24 {
                if let Some(c) = ch
                    && !matches!(c, 1 | 6 | 11)
                {
                    let alt = cleanest_channel(snap, name, false, Some(c))
                        .map_or("1, 6, or 11".to_string(), |(best, n)| format!("channel {best} ({n} overlapping APs)"));
                    items.push(AdviceItem {
                        id: format!("wifi_24_overlap_{name}"),
                        code: "wifi_24_overlap".into(),
                        args: args(&[("iface", name.to_string()), ("ch", c.to_string()), ("alt", alt.to_string())]),
                        severity: "warn".into(),
                        category: "wifi".into(),
                        title: format!("{name}: 2.4 GHz uses overlapping channel {c}"),
                        evidence: "Channels other than 1, 6, and 11 overlap both neighbouring channels".into(),
                        recommendation: format!("Switch 2.4 GHz radio to {alt} with 20 MHz width."),
                    });
                }
                if w.width_mhz == Some(40) {
                    items.push(AdviceItem {
                        id: format!("wifi_24_40mhz_{name}"),
                        code: "wifi_24_40mhz".into(),
                        args: args(&[("iface", name.to_string())]),
                        severity: "warn".into(),
                        category: "wifi".into(),
                        title: format!("{name}: 40 MHz channel width on 2.4 GHz"),
                        evidence: "40 MHz consumes two thirds of the 2.4 GHz band and increases collisions".into(),
                        recommendation: "Set 2.4 GHz channel width to 20 MHz in router wireless settings.".into(),
                    });
                }
            }

            if let Some(cl) = &st.channel_load
                && cl.busy_pct > limits::BUSY_CHANNEL_PCT
                && let Some(c) = ch
                && (is_24 || is_5)
                && let Some((best, cnt)) = cleanest_channel(snap, name, is_5, Some(c))
                && best != c
            {
                items.push(AdviceItem {
                    id: format!("wifi_congestion_{name}"),
                    code: "wifi_congestion".into(),
                    args: args(&[
                        ("iface", name.to_string()),
                        ("ch", c.to_string()),
                        ("busy", format!("{:.0}", cl.busy_pct)),
                        ("best", best.to_string()),
                        ("n", cnt.to_string()),
                    ]),
                    severity: "warn".into(),
                    category: "wifi".into(),
                    title: format!("{name}: channel {c} is congested ({:.0}% busy)", cl.busy_pct),
                    evidence: format!("Airtime busy {:.1}% on ch {c}", cl.busy_pct),
                    recommendation: format!("Try switching to channel {best} ({cnt} nearby APs seen in scan)."),
                });
            }

            if let Some(scan) = snap.last_scan.get(name)
                && let Some(assoc) = scan.bss.iter().find(|b| b.associated || w.bssid.as_deref() == Some(b.bssid.as_str()))
            {
                if let Some(sec) = assoc.security.as_deref() {
                    if matches!(sec, "Open" | "WEP") {
                        items.push(AdviceItem {
                            id: format!("wifi_sec_{name}"),
                            code: "wifi_sec".into(),
                            args: args(&[("iface", name.to_string()), ("sec", sec.to_string()), ("bssid", assoc.bssid.clone())]),
                            severity: "critical".into(),
                            category: "security".into(),
                            title: format!("{name}: insecure Wi-Fi encryption ({sec})"),
                            evidence: format!("Connected BSS {} uses {sec}", assoc.bssid),
                            recommendation: "Switch Wi-Fi security to WPA2-PSK (AES) or WPA3-SAE immediately.".into(),
                        });
                    } else if matches!(sec, "WPA" | "WPA2-TKIP") {
                        items.push(AdviceItem {
                            id: format!("wifi_tkip_{name}"),
                            code: "wifi_tkip".into(),
                            args: args(&[("iface", name.to_string()), ("sec", sec.to_string()), ("bssid", assoc.bssid.clone())]),
                            severity: "warn".into(),
                            category: "security".into(),
                            title: format!("{name}: legacy cipher ({sec}) enabled"),
                            evidence: format!("Connected BSS {} still advertises legacy {sec}", assoc.bssid),
                            recommendation: "Disable TKIP / WPA1 and require AES-CCMP (WPA2) or WPA3.".into(),
                        });
                    }
                }
                if assoc.wps {
                    items.push(AdviceItem {
                        id: format!("wifi_wps_{name}"),
                        code: "wifi_wps".into(),
                        args: args(&[("iface", name.to_string()), ("bssid", assoc.bssid.clone())]),
                        severity: "warn".into(),
                        category: "security".into(),
                        title: format!("{name}: WPS advertised on AP"),
                        evidence: format!("WPS vendor IE present on {}", assoc.bssid),
                        recommendation: "Disable WPS in router Wi-Fi settings to block brute-force PIN attacks.".into(),
                    });
                }
            }
        }
    }

    if let Some(a) = audit {
        let gw = a.gateway_ip.as_deref().unwrap_or("gateway");
        for p in &a.ports {
            if p.risk == "high" {
                items.push(AdviceItem {
                    id: format!("port_high_{}", p.port),
                    code: "port_high".into(),
                    args: args(&[("service", p.service.clone()), ("port", p.port.to_string()), ("gw", gw.to_string())]),
                    severity: "critical".into(),
                    category: "security".into(),
                    title: format!("Insecure {} port ({}) open on {gw}", p.service, p.port),
                    evidence: format!("TCP connect succeeded to {gw}:{}", p.port),
                    recommendation: format!("Disable {} in router administration/services settings.", p.service),
                });
            } else if p.risk == "warn" {
                items.push(AdviceItem {
                    id: format!("port_http_{}", p.port),
                    code: "port_http".into(),
                    args: args(&[("port", p.port.to_string()), ("gw", gw.to_string())]),
                    severity: "warn".into(),
                    category: "security".into(),
                    title: format!("Plaintext HTTP admin ({}) without HTTPS on {gw}", p.port),
                    evidence: format!("Port {} answered while HTTPS (443) is closed", p.port),
                    recommendation: "Enable HTTPS management for the router admin UI if firmware supports it.".into(),
                });
            }
        }
    }

    if let Some(r) = &snap.router {
        if let Some(ws) = &r.wan_status
            && !ws.eq_ignore_ascii_case("connected")
        {
            items.push(AdviceItem {
                id: "router_wan_down".into(),
                code: "router_wan_down".into(),
                args: args(&[("status", ws.to_string())]),
                severity: "critical".into(),
                category: "router".into(),
                title: format!("Router WAN status is {ws}"),
                evidence: r.last_error.clone().unwrap_or_else(|| format!("UPnP WAN status: {ws}")),
                recommendation: "Problem is on the modem/ISP side; check coax/fibre cable and modem logs.".into(),
            });
        }
        let max_net_rtt = snap.ifaces.values().filter_map(|i| i.last.as_ref()?.net.rtt_ms).fold(0.0f64, f64::max);
        let wan_mbps = r.wan_rx_mbps.unwrap_or(0.0).max(r.wan_tx_mbps.unwrap_or(0.0));
        if wan_mbps > 50.0 && max_net_rtt > limits::BUFFERBLOAT_RTT_MS {
            items.push(AdviceItem {
                id: "router_bufferbloat".into(),
                code: "router_bufferbloat".into(),
                args: args(&[("mbps", format!("{wan_mbps:.1}")), ("rtt", format!("{max_net_rtt:.0}"))]),
                severity: "warn".into(),
                category: "router".into(),
                title: "Possible router bufferbloat under load".into(),
                evidence: format!("WAN traffic {wan_mbps:.1} Mbit/s with {max_net_rtt:.0} ms internet RTT"),
                recommendation: "Enable SQM / Smart Queue Management or QoS bandwidth shaping on the router.".into(),
            });
        }
    }

    if let Some(h) = &snap.host {
        if h.throttled {
            items.push(AdviceItem {
                id: "host_throttled".into(),
                code: "host_throttled".into(),
                args: args(&[]),
                severity: "critical".into(),
                category: "observer".into(),
                title: "Observer host undervoltage / throttling".into(),
                evidence: "Host telemetry reported active throttling".into(),
                recommendation: "Use a stronger USB power supply on the monitoring device so measurements stay reliable.".into(),
            });
        }
        if h.clock_synced == Some(false) {
            items.push(AdviceItem {
                id: "host_ntp".into(),
                code: "host_ntp".into(),
                args: args(&[]),
                severity: "warn".into(),
                category: "observer".into(),
                title: "Observer system clock is not NTP-synced".into(),
                evidence: "timedatectl / NTP sync reported false".into(),
                recommendation: "Ensure NTP sync works so multi-room session comparisons stay aligned.".into(),
            });
        }
        if let Some(t) = h.temp_c
            && t >= 75.0
        {
            items.push(AdviceItem {
                id: "host_temp".into(),
                code: "host_temp".into(),
                args: args(&[("temp", format!("{t:.1}"))]),
                severity: if t >= 85.0 { "critical" } else { "warn" }.into(),
                category: "observer".into(),
                title: format!("High observer CPU temperature ({t:.1} °C)"),
                evidence: format!("Host thermal sensor reads {t:.1} °C"),
                recommendation: "Improve ventilation around the monitoring box.".into(),
            });
        }
    }

    // The live verdict leads: the advisor must never say "no issues" while paths are failing.
    items.extend(verdict_item(snap));
    items.extend(one_path_item(snap));

    items.sort_by_key(|i| ["critical", "warn", "info"].iter().position(|s| *s == i.severity).unwrap_or(3));

    if items.is_empty() {
        items.push(AdviceItem {
            id: "all_clean".into(),
            code: "all_clean".into(),
            args: args(&[]),
            severity: "ok".into(),
            category: "wifi".into(),
            title: "No common configuration or security issues detected".into(),
            evidence: "Checked Wi-Fi channels, encryption, power save, host health, and gateway ports".into(),
            recommendation: "Keep monitoring across target rooms and check the report after overnight runs.".into(),
        });
    }

    AdviceResponse { generated_at: Utc::now(), items }
}

/// The item of the live verdict: the stall item while the verdict has the stall caveat (task
/// 0364), else the item of its layer; none for a healthy verdict.
fn verdict_item(snap: &LiveSnapshot) -> Option<AdviceItem> {
    let v = snap.verdict?.verdict;
    if snap.host_stall_caveat() {
        return Some(host_stall_item(v));
    }
    let (severity, title, rec) = verdict_advice(v);
    if severity.is_empty() {
        return None;
    }
    let since = snap.verdict_since.map(|t| t.to_rfc3339()).unwrap_or_default();
    Some(AdviceItem {
        id: format!("verdict_{}", v.as_str()),
        code: format!("verdict_{}", v.as_str()),
        args: args(&[("since", since)]),
        severity: severity.into(),
        category: "network".into(),
        title: title.into(),
        evidence: format!("Live verdict: {}", v.as_str()),
        recommendation: rec.into(),
    })
}

/// The live verdict `v` can come from a stall of the measuring host (task 0364): the item names
/// the host, in place of the item of the layer.
fn host_stall_item(v: Verdict) -> AdviceItem {
    let verdict = v.as_str();
    AdviceItem {
        id: "verdict_host_stalled".into(),
        code: "verdict_host_stalled".into(),
        args: args(&[("verdict", verdict.to_string())]),
        severity: "warn".into(),
        category: "observer".into(),
        title: "Measuring host stalled: the live verdict is not confirmed".into(),
        evidence: format!("The ticks of the measuring host started late or ran long; the live verdict {verdict} can come from the host."),
        recommendation:
            "Reduce the load on the measuring host (CPU, disk, power saving). The verdict is confirmed after a few ticks on time.".into(),
    }
}

/// A live layer in which one path alone takes part does not exclude the router itself (ADR 0010).
/// The monitor decides "one path" (`LiveVerdict::one_path`), so the advice says what the alert
/// and the headline say (task 0317).
fn one_path_item(snap: &LiveSnapshot) -> Option<AdviceItem> {
    snap.router_not_excluded().then(|| AdviceItem {
        id: "verdict_one_path".into(),
        code: "verdict_one_path".into(),
        args: args(&[]),
        severity: "info".into(),
        category: "network".into(),
        title: "One path: the router itself is not excluded".into(),
        evidence: "Only one path takes part in the live verdict: it comes from that path alone.".into(),
        recommendation: "Connect a second path (for example Ethernet) to confirm that the router works.".into(),
    })
}

/// Severity, title and recommendation for a live layer verdict; empty for a healthy one.
fn verdict_advice(v: Verdict) -> (&'static str, &'static str, &'static str) {
    match v {
        Verdict::WifiProblem => (
            "critical",
            "Wi-Fi is failing while the cable path works",
            "The fault is on the wireless hop: check signal, channel and interference for this room before blaming the line.",
        ),
        Verdict::WiredProblem => (
            "warn",
            "The wired path is failing while Wi-Fi works",
            "Check the Ethernet cable, the router port and the observer's network adapter.",
        ),
        Verdict::RouterProblem => (
            "critical",
            "All paths fail at the router",
            "The router stopped answering on the LAN: note the time, check its lights and logs, and whether it restarted.",
        ),
        Verdict::LineProblem => (
            "critical",
            "The line to the provider is failing",
            "The router answers but the provider's first hop does not: report the times to the ISP.",
        ),
        Verdict::InternetProblem => (
            "warn",
            "Internet targets fail beyond the provider",
            "The local network and the provider answer; the problem is further upstream.",
        ),
        Verdict::UpstreamProblem => (
            "critical",
            "The connection fails beyond the router",
            "The router answers but the connection fails beyond it; the answers of the provider's first hop do not show whether the line or the internet failed: report the times to the ISP.",
        ),
        Verdict::RouterOrBeyond => (
            "critical",
            "The fault is the router or the connection behind it",
            "No path proves that the router answered through the whole outage, so the two cannot be told apart. Look at the lights of the router and open its page from a device on a cable. No page: restart the router. The page opens: the router works, so look at its internet (WAN) status.",
        ),
        Verdict::Dns => (
            "warn",
            "Name resolution (DNS) is failing",
            "Addresses answer but names do not resolve. The report names the DNS server that failed: for the router's DNS, check or restart the router; for the provider's DNS, set a public DNS server in the router.",
        ),
        Verdict::Mixed => (
            "warn",
            "Paths fail at different points",
            "Wi-Fi and the cable fail at different layers at the same time: check each path on its own before you look for one cause.",
        ),
        Verdict::AllOk | Verdict::SinglePath | Verdict::Unknown => ("", "", ""),
    }
}

#[cfg(test)]
mod tests;

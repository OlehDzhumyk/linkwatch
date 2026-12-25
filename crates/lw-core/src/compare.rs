//! Multi-observer and multi-session comparison (`linkwatch compare`).
//!
//! Recognises whether sessions were recorded on the same network via their
//! [`NetworkFingerprint`], aligns overlapping sessions in UTC within a configurable
//! clock tolerance, excludes observer-origin faults, and separates shared outages
//! (router/line/ISP) from local Wi-Fi or band-specific problems. Also provides
//! side-by-side comparison for sequential runs (e.g. bedroom 1 vs bedroom 2, or 2.4 vs 5 GHz).

use crate::analyze::{IfaceReport, Report, SessionBlind, SessionResult};
use crate::model::{Msg, NetworkFingerprint, mac_octets, mac_text};
use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;
use std::collections::BTreeSet;

mod best_worst;
mod cluster;
mod findings;
mod kind;
pub mod one_path;
mod rows;
mod span;
mod stayed_up;
mod trust;

pub use rows::before_after;
pub(crate) use stayed_up::path_stayed_up;
pub(crate) use trust::is_polluted;

#[derive(Debug, Clone)]
pub struct CompareOpts {
    pub tolerance_s: f64,
}

impl CompareOpts {
    /// How far the clocks of two sessions can be apart.
    pub(crate) fn tolerance(&self) -> chrono::Duration {
        span::tolerance(self.tolerance_s)
    }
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

/// The reason code of a `Likely` pair that also has the same ISP hop.
const LIKELY_WITH_ISP: &str = "n_likely_isp";

/// Compares two sessions' network fingerprints to tell whether they tested the same network. A MAC that
/// names no device ([`mac_octets`]) is missing: it decides nothing (task 0648).
pub(crate) fn match_networks(a: &NetworkFingerprint, b: &NetworkFingerprint) -> (NetworkMatch, Msg) {
    use crate::msg;
    let a_mac = a.gateway_mac.as_deref().and_then(mac_octets);
    let b_mac = b.gateway_mac.as_deref().and_then(mac_octets);
    if let (Some(ma), Some(mb)) = (a_mac, b_mac)
        && ma == mb
    {
        return (NetworkMatch::Same, msg!("n_same_mac", "same gateway MAC ({mac})", mac = mac_text(ma)));
    }
    let a_bss: BTreeSet<[u8; 6]> = a.bssids.iter().filter_map(|s| mac_octets(s)).collect();
    let b_bss: BTreeSet<[u8; 6]> = b.bssids.iter().filter_map(|s| mac_octets(s)).collect();
    if let Some(shared) = a_bss.intersection(&b_bss).next() {
        return (NetworkMatch::Same, msg!("n_same_bssid", "shared router BSSID ({bssid})", bssid = mac_text(*shared)));
    }
    if let (Some(ma), Some(mb)) = (a_mac, b_mac) {
        return (NetworkMatch::Different, msg!("n_diff_mac", "different gateway MACs ({a} vs {b})", a = mac_text(ma), b = mac_text(mb)));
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
    /// False when no interface has a tick with probes: the numbers above are zeros nobody measured.
    pub measured: bool,
    /// The observer is polluted, so the comparison does not rank this point (rule M15).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_ranked: bool,
    /// Filled by the caller from a site plan (`Site::attach_rf`); `None` in `compare` itself.
    pub rf: Option<RfPathEstimate>,
}

impl SessionRow {
    /// The mark of a point that the comparison does not rank (`not_ranked`): the one text for the
    /// Markdown of the comparison, the support pack and the web (message `m.cp_not_ranked`).
    pub fn not_ranked_mark() -> Msg {
        crate::msg!("cp_not_ranked", "not ranked")
    }

    /// The one rule for [`SessionRow::measured`]: some interface has a tick with probes.
    pub fn measures(report: &Report) -> bool {
        report.ifaces.iter().any(IfaceReport::measured)
    }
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
    /// Only polluted observers saw it (rule M15).
    NotConfirmed,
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
    /// What the comparison as a whole cannot judge: no clean observer (rule M15).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blinds: Vec<SessionBlind>,
    /// UTC offset (s) of the first session; the Markdown report shows times in it.
    #[serde(skip)]
    pub tz_offset_s: i32,
}

impl PairMatch {
    /// How much the pair proves, the least first. A likely pair without the ISP hop proves less than one
    /// with it.
    fn strength(&self) -> u8 {
        match self.match_kind {
            NetworkMatch::Different => 0,
            NetworkMatch::Unknown => 1,
            NetworkMatch::Likely if self.reason_msg.code != LIKELY_WITH_ISP => 2,
            NetworkMatch::Likely => 3,
            NetworkMatch::Same => 4,
        }
    }
}

impl CompareReport {
    /// The pair that decides the network finding and gives its reason: the weakest one, the first of
    /// equal ones. The support report takes the same pair (task 0700).
    pub fn weakest_match(&self) -> Option<&PairMatch> {
        self.network_matches.iter().min_by_key(|m| m.strength())
    }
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

    // 1. Pairwise network fingerprint matches. 2. Clock warnings.
    rep.network_matches = pair_matches(&sessions);
    warn_clocks(&mut rep, &sessions);

    // 3. Per-session rows & band metadata.
    let mut session_bands: Vec<BTreeSet<String>> = Vec::with_capacity(sessions.len());
    for s in &sessions {
        let row = SessionRow::of(s);
        session_bands.push(row.bands.iter().cloned().collect());
        rep.sessions.push(row);
    }

    // 4. Overlap duration where >= 2 sessions were active simultaneously.
    rep.overlap_hours = cluster::total_multi_observer_hours(&sessions);

    // 5. Cluster network-caused episodes (`Episode::is_network_caused`) across sessions within ±tolerance_s.
    let trust = trust::Trust::of(&sessions);
    let (correlated, tally) = cluster::correlate(&sessions, &session_bands, opts, &trust);
    rep.correlated = correlated;

    // 6. Plain-language findings. 7. What a polluted observer cannot confirm (rule M15).
    findings::say_findings(&mut rep, &sessions, tally, opts);
    trust.apply(&mut rep);

    if let Some(m) = best_worst::finding(&rep.sessions) {
        rep.say(m);
    }

    rep
}

fn pair_matches(sessions: &[SessionResult]) -> Vec<PairMatch> {
    let mut out = Vec::new();
    for (i, a) in sessions.iter().enumerate() {
        for b in &sessions[i + 1..] {
            let (match_kind, reason) = match_networks(&a.network, &b.network);
            out.push(PairMatch { a: a.label.clone(), b: b.label.clone(), match_kind, reason: reason.text.clone(), reason_msg: reason });
        }
    }
    out
}

fn warn_clocks(rep: &mut CompareReport, sessions: &[SessionResult]) {
    for s in sessions {
        if s.clock_synced == Some(false) {
            rep.warn_clock(crate::msg!(
                "cw_ntp",
                "{label}: clock was NOT NTP-synchronized; concurrent overlap alignment may drift beyond ±{tol}s",
                label = s.label,
                tol = format!("{:.0}", rep.tolerance_s)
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
        let known = |v: String| if x.measured { v } else { best_worst::NO_DATA.to_string() };
        let mark = if x.not_ranked { format!(" ({})", SessionRow::not_ranked_mark().text) } else { String::new() };
        let _ = writeln!(
            s,
            "| {}{mark} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            cell(&x.label),
            x.iface,
            if x.bands.is_empty() { "-".into() } else { x.bands.join(",") },
            known(format!("{:.1}", x.hours)),
            known(format!("{:.2}%", x.availability_pct)),
            known(format!("{} ({:.2})", x.outages, x.outages_per_h)),
            known(format!("{} ({:.2})", x.micro_drops, x.micro_per_h)),
            x.gw_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
            x.net_rtt_med.map_or("-".into(), |v| format!("{v:.1} ms")),
            x.signal_med.map_or("-".into(), |v| format!("{} dBm", crate::verdict::printed_dbm(v))),
            x.speed_med_mbps.map_or("-".into(), |v| format!("{v:.1} Mb/s")),
            // Counted from the host's own events, so it is real also without a tick.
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

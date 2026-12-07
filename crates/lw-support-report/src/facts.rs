//! `PackFacts`: the measurements of all sessions that `build_pack` reads, counted once.
//!
//! Only counts and flags of the analyzed reports live here. The rules that judge them
//! (`wifi_only_fault`, `load_only_fault`, asks, readiness, ruled-out facts) are in
//! `lw_core::pack_rules`.

use crate::analyze::{Episode, IfaceReport, TrustLevel, is_load_provoked};
use crate::incident_rows::{self, fmt_stamp};
use crate::model::{IfaceRole, IncidentOrigin, Verdict};
use crate::points;
use crate::redact::Redactor;
use crate::session::SessionResult;
use crate::{SupportInput, verdict};
use lw_core::pack_rules::{self, RuleFacts};
use std::collections::BTreeSet;

/// The aggregate of all sessions of a pack.
pub(crate) struct PackFacts<'a> {
    pub(crate) wired_count: usize,
    pub(crate) wired_healthy: usize,
    pub(crate) wifi_count: usize,
    pub(crate) dual_path: bool,
    pub(crate) all_ntp_synced: bool,
    pub(crate) any_power_save: bool,
    pub(crate) any_polluted: bool,
    pub(crate) any_gaps: bool,
    pub(crate) max_hours: f64,
    pub(crate) min_tick_s: f64,
    pub(crate) total_net_incidents: u32,
    pub(crate) total_obs_incidents: u32,
    pub(crate) total_load_incidents: u32,
    pub(crate) line_incidents: u32,
    pub(crate) router_incidents: u32,
    pub(crate) beyond_router: u32,
    pub(crate) upstream_incidents: u32,
    pub(crate) dns_incidents: u32,
    pub(crate) wifi_incidents: u32,
    pub(crate) mixed_incidents: u32,
    pub(crate) router_resets: u32,
    pub(crate) rogue_dhcp: bool,
    pub(crate) dhcp_server_changed: bool,
    pub(crate) wifi_path_incidents: u32,
    pub(crate) has_router_telemetry: bool,
    pub(crate) loaded_rtt_peak: Option<f64>,
    pub(crate) idle_rtt_med: Option<f64>,
    pub(crate) worst_signal: Option<f64>,
    pub(crate) max_retry_rate: Option<f64>,
    pub(crate) evening_speed_collapse: bool,
    pub(crate) evening_rtt_spike: bool,
    /// Network-caused or inconclusive episodes that load did not provoke, with the session index.
    pub(crate) unprovoked_eps: Vec<(usize, &'a Episode)>,
    /// Start stamps of the load-provoked episodes.
    pub(crate) load_eps_ts: Vec<String>,
    /// The redacted notes of the sessions.
    pub(crate) free_text_notes: BTreeSet<String>,
}

impl<'a> PackFacts<'a> {
    /// Counts the facts of `sessions`.
    pub fn collect(sessions: &'a [SessionResult], redactor: &Redactor) -> Self {
        let mut f = Self::empty(!sessions.is_empty());
        for (idx, s) in sessions.iter().enumerate() {
            f.add_counts(s);
            f.add_observer(s);
            let (s_has_wired, s_has_wifi) = f.add_ifaces(&s.report.ifaces);
            if s_has_wired && s_has_wifi {
                f.dual_path = true;
            }
            for m in &s.report.findings_msg {
                if m.code == "f_evening_speed" {
                    f.evening_speed_collapse = true;
                } else if m.code == "f_evening_rtt" {
                    f.evening_rtt_spike = true;
                }
            }
            f.add_episodes(idx, s);
            if let Some(note) = s.meta.as_ref().and_then(|m| m.note.as_deref()) {
                let trimmed = redactor.text(note.trim());
                if !trimmed.is_empty() {
                    f.free_text_notes.insert(trimmed);
                }
            }
        }
        f
    }

    fn empty(all_ntp_synced: bool) -> Self {
        Self {
            wired_count: 0,
            wired_healthy: 0,
            wifi_count: 0,
            dual_path: false,
            all_ntp_synced,
            any_power_save: false,
            any_polluted: false,
            any_gaps: false,
            max_hours: 0.0,
            min_tick_s: 1.0,
            total_net_incidents: 0,
            total_obs_incidents: 0,
            total_load_incidents: 0,
            line_incidents: 0,
            router_incidents: 0,
            beyond_router: 0,
            upstream_incidents: 0,
            dns_incidents: 0,
            wifi_incidents: 0,
            mixed_incidents: 0,
            router_resets: 0,
            rogue_dhcp: false,
            dhcp_server_changed: false,
            wifi_path_incidents: 0,
            has_router_telemetry: false,
            loaded_rtt_peak: None,
            idle_rtt_med: None,
            worst_signal: None,
            max_retry_rate: None,
            evening_speed_collapse: false,
            evening_rtt_spike: false,
            unprovoked_eps: Vec::new(),
            load_eps_ts: Vec::new(),
            free_text_notes: BTreeSet::new(),
        }
    }

    pub(crate) fn has_wired(&self) -> bool {
        self.wired_count > 0
    }

    pub(crate) fn has_wifi(&self) -> bool {
        self.wifi_count > 0
    }

    /// The facts of the sessions of `input`, as the pack rules read them.
    pub(crate) fn rule_facts(&self, input: &SupportInput<'_>) -> RuleFacts {
        let risks = || {
            let ports = input.router_audit.into_iter().flat_map(|a| &a.ports);
            ports.filter(|p| pack_rules::is_risky_port(p.open, &p.risk))
        };
        RuleFacts {
            has_sessions: !input.sessions.is_empty(),
            has_wired: self.has_wired(),
            has_wifi: self.has_wifi(),
            all_wired_healthy: self.wired_healthy == self.wired_count,
            dual_path: self.dual_path,
            all_ntp_synced: self.all_ntp_synced,
            any_power_save: self.any_power_save,
            any_polluted: self.any_polluted,
            any_gaps: self.any_gaps,
            max_hours: self.max_hours,
            network_incidents: self.total_net_incidents,
            load_incidents: self.total_load_incidents,
            observer_incidents: self.total_obs_incidents,
            router_incidents: self.router_incidents,
            beyond_router_incidents: self.beyond_router,
            dns_incidents: self.dns_incidents,
            wifi_incidents: self.wifi_incidents,
            wifi_path_incidents: self.wifi_path_incidents,
            mixed_incidents: self.mixed_incidents,
            worst_signal_dbm: self.worst_signal,
            max_retry_per_min: self.max_retry_rate,
            router_resets: self.router_resets,
            has_router_telemetry: self.has_router_telemetry,
            router_audit_uptime_s: input.router_audit.and_then(|a| a.uptime_s),
            rogue_dhcp: self.rogue_dhcp,
            line_incidents: self.line_incidents,
            upstream_incidents: self.upstream_incidents,
            loaded_rtt_peak_ms: self.loaded_rtt_peak,
            idle_rtt_ms: self.idle_rtt_med,
            evening_speed_collapse: self.evening_speed_collapse,
            evening_rtt_spike: self.evening_rtt_spike,
            evening_lan_surge: has_evening_lan_surge(input.sessions),
            risky_ports: risks().next().is_some(),
            high_risk_ports: risks().any(|p| p.risk == "high"),
            known_cves: input.cve.is_some_and(|c| c.total > 0),
            exploited_cves: input.cve.is_some_and(|c| c.kev_count > 0),
        }
    }

    /// Hours, tick and the incident counts of one session.
    fn add_counts(&mut self, s: &SessionResult) {
        self.max_hours = self.max_hours.max(points::measured_hours(&s.report));
        if s.report.tick_s > 0.0 {
            self.min_tick_s = s.report.tick_s;
        }
        self.total_net_incidents += s.report.network_incidents;
        self.total_obs_incidents += s.report.observer_incidents;
        self.total_load_incidents += s.report.load_incidents;
        self.line_incidents += incident_rows::incidents_of(&s.report, Verdict::LineProblem);
        self.router_incidents += incident_rows::incidents_of(&s.report, Verdict::RouterProblem);
        self.beyond_router += incident_rows::beyond_router_incidents(&s.report);
        self.upstream_incidents += incident_rows::incidents_of(&s.report, Verdict::UpstreamProblem);
        self.dns_incidents += incident_rows::incidents_of(&s.report, Verdict::Dns);
        self.wifi_incidents += incident_rows::incidents_of(&s.report, Verdict::WifiProblem);
        self.mixed_incidents += incident_rows::incidents_of(&s.report, Verdict::Mixed);
    }

    /// Clock, power save, host pollution, gaps, router telemetry and DHCP of one session.
    fn add_observer(&mut self, s: &SessionResult) {
        if s.clock_synced != Some(true) || s.report.observer_findings_msg.iter().any(|m| m.code == "o_ntp") {
            self.all_ntp_synced = false;
        }
        if s.report.observer_findings_msg.iter().any(|m| m.code == "o_power_save") {
            self.any_power_save = true;
        }
        // Power-save has its own warning; other host pollution (late ticks, throttling) too.
        if s.report.observer_trust.level == TrustLevel::Polluted && s.report.observer_trust.reasons.iter().any(|m| m.code != "t_power_save")
        {
            self.any_polluted = true;
        }
        if !s.gaps.is_empty() || !s.report.monitor_gaps.is_empty() {
            self.any_gaps = true;
        }
        self.has_router_telemetry |= s.report.router.as_ref().is_some_and(|rr| rr.samples > 0);
        let evidence = verdict::Evidence::of_report(&s.report);
        self.router_resets += evidence.router_resets;
        self.dhcp_server_changed |= evidence.dhcp_server_changed;
        self.rogue_dhcp |= s.report.security_events.iter().any(|ev| verdict::is_gateway_or_dhcp_change(ev));
    }

    /// The paths of one session. Returns whether it had a wired and a Wi-Fi path.
    fn add_ifaces(&mut self, ifaces: &[IfaceReport]) -> (bool, bool) {
        let mut s_has_wired = false;
        let mut s_has_wifi = false;
        for iface in ifaces {
            if iface.ticks == 0 && !iface.had_link {
                continue;
            }
            match iface.role {
                Some(IfaceRole::Ethernet) => {
                    s_has_wired = true;
                    self.add_wired(iface);
                }
                Some(IfaceRole::Wifi) => {
                    s_has_wifi = true;
                    self.add_wifi(iface);
                }
                _ => {}
            }
        }
        (s_has_wired, s_has_wifi)
    }

    fn add_wired(&mut self, iface: &IfaceReport) {
        self.wired_count += 1;
        if pack_rules::is_healthy_wired(iface.availability_pct) {
            self.wired_healthy += 1;
        }
        if let Some(v) = iface.net_rtt_med {
            self.idle_rtt_med = Some(self.idle_rtt_med.map_or(v, |c| c.min(v)));
        }
        if let Some(v) = iface.loaded_net_rtt_med {
            self.loaded_rtt_peak = Some(self.loaded_rtt_peak.map_or(v, |c| c.max(v)));
        }
    }

    fn add_wifi(&mut self, iface: &IfaceReport) {
        self.wifi_count += 1;
        if let Some(sig) = iface.signal_med {
            self.worst_signal = Some(self.worst_signal.map_or(sig, |c| c.min(sig)));
        }
        if let Some(r) = iface.retry_rate_per_min {
            self.max_retry_rate = Some(self.max_retry_rate.map_or(r, |c| c.max(r)));
        }
        if let Some(v) = iface.loaded_net_rtt_med {
            self.loaded_rtt_peak = Some(self.loaded_rtt_peak.map_or(v, |c| c.max(v)));
        }
        if self.idle_rtt_med.is_none()
            && let Some(v) = iface.net_rtt_med
        {
            self.idle_rtt_med = Some(v);
        }
    }

    /// The non-observer episodes of one session.
    fn add_episodes(&mut self, idx: usize, s: &'a SessionResult) {
        for ep in &s.report.episodes {
            if ep.origin == IncidentOrigin::Observer {
                continue;
            }
            if ep.role == IfaceRole::Wifi && ep.is_network_caused() {
                self.wifi_path_incidents += 1;
            }
            if is_load_provoked(ep) {
                self.load_eps_ts.push(fmt_stamp(ep.start, s.report.tz()));
            } else if ep.is_network_caused() || ep.is_inconclusive() {
                // Inconclusive episodes stay in the log, marked as such. They never reach the
                // ISP, router or DNS timestamps below.
                self.unprovoked_eps.push((idx, ep));
            }
        }
    }
}

fn has_evening_lan_surge(sessions: &[SessionResult]) -> bool {
    sessions.iter().any(|s| s.report.findings_msg.iter().any(|m| m.code == "f_lan_evening"))
}

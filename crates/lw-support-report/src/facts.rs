//! `PackFacts`: the measurements of all sessions that `build_pack` reads, counted once.
//!
//! Only counts and flags of the analyzed reports live here. The rules that judge them
//! (`wifi_only_fault`, `load_only_fault`, asks, readiness, ruled-out facts) are in
//! `lw_core::pack_rules`.

use crate::analyze::{Episode, IfaceReport, TrustLevel, is_load_provoked};
use crate::i18n::ProbeTick;
use crate::incident_rows::fmt_stamp;
use crate::model::{IfaceRole, IncidentOrigin};
use crate::redact::Redactor;
use crate::session::SessionResult;
use crate::{SupportInput, verdict};
use lw_core::compare::SessionRow;
use lw_core::pack_rules::{self, ClockSync, EveningSigns, LayerIncidents, RuleFacts};
use std::collections::BTreeSet;

/// The tick that a pack without any session tick names: the default probe interval.
const DEFAULT_TICK_S: f64 = 1.0;

/// The aggregate of all sessions of a pack.
pub(crate) struct PackFacts<'a> {
    pub(crate) wired_count: usize,
    /// The wired paths of the counted sessions (`pack_rules::counted_sessions`).
    pub(crate) counted_wired_paths: usize,
    /// Those of `counted_wired_paths` that are healthy.
    pub(crate) counted_healthy: usize,
    pub(crate) wifi_count: usize,
    pub(crate) dual_path: bool,
    pub(crate) clock: ClockSync,
    pub(crate) any_power_save: bool,
    /// A session did not read the power-save state of a Wi-Fi path (`IfaceReport::power_save_unknown`).
    pub(crate) power_save_unread: bool,
    pub(crate) any_polluted: bool,
    pub(crate) any_gaps: bool,
    pub(crate) max_hours: f64,
    pub(crate) tick: ProbeTick,
    pub(crate) total_obs_incidents: u32,
    pub(crate) total_load_incidents: u32,
    pub(crate) router_resets: u32,
    /// The DHCP server of the LAN changed in a session: the one rule `Evidence::dhcp_server_changed`
    /// (task 0498). The headline, the readiness and the asks read it.
    pub(crate) dhcp_server_changed: bool,
    pub(crate) has_router_telemetry: bool,
    pub(crate) loaded_rtt_peak: Option<f64>,
    pub(crate) idle_rtt_med: Option<f64>,
    pub(crate) worst_signal: Option<f64>,
    pub(crate) max_retry_rate: Option<f64>,
    pub(crate) evening: EveningSigns,
    /// Network-caused or inconclusive episodes that load did not provoke, with the session index:
    /// the incident table, `incidents_total` and `listed`. Of the counted sessions only
    /// (`pack_rules::counted_episodes`), as the headline and the asks (task 0489).
    pub(crate) unprovoked_eps: Vec<(usize, &'a Episode)>,
    /// Start stamps of the load-provoked episodes, newest first ([`load_stamps`]).
    pub(crate) load_eps_ts: Vec<String>,
    /// The redacted notes of the sessions.
    pub(crate) free_text_notes: BTreeSet<String>,
}

impl<'a> PackFacts<'a> {
    /// Counts the facts of `sessions`.
    pub fn collect(sessions: &'a [SessionResult], redactor: &Redactor) -> Self {
        let mut f = Self::empty();
        f.evening = EveningSigns::from_sessions(sessions);
        f.clock = sessions.iter().map(clock_sync).max().unwrap_or_default();
        f.tick = probe_tick(sessions);
        for s in sessions {
            f.add_counts(s);
            f.add_observer(s);
            let (s_has_wired, s_has_wifi) = f.add_ifaces(&s.report.ifaces);
            if s_has_wired && s_has_wifi {
                f.dual_path = true;
            }
            if let Some(note) = s.meta.as_ref().and_then(|m| m.note.as_deref()) {
                let trimmed = redactor.text(note.trim());
                if !trimmed.is_empty() {
                    f.free_text_notes.insert(trimmed);
                }
            }
        }
        pack_rules::counted_sessions(sessions).for_each(|s| f.add_load(s));
        f.load_eps_ts = load_stamps(sessions);
        pack_rules::counted_episodes(sessions).enumerate().for_each(|(idx, eps)| f.add_episodes(idx, eps));
        f
    }

    fn empty() -> Self {
        Self {
            wired_count: 0,
            counted_wired_paths: 0,
            counted_healthy: 0,
            wifi_count: 0,
            dual_path: false,
            clock: ClockSync::default(),
            any_power_save: false,
            power_save_unread: false,
            any_polluted: false,
            any_gaps: false,
            max_hours: 0.0,
            tick: ProbeTick { smallest_s: DEFAULT_TICK_S, or_slower: false },
            total_obs_incidents: 0,
            total_load_incidents: 0,
            router_resets: 0,
            dhcp_server_changed: false,
            has_router_telemetry: false,
            loaded_rtt_peak: None,
            idle_rtt_med: None,
            worst_signal: None,
            max_retry_rate: None,
            evening: EveningSigns::default(),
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
            counted_wired: self.counted_wired_paths > 0,
            has_wifi: self.has_wifi(),
            all_wired_healthy: self.counted_healthy == self.counted_wired_paths,
            dual_path: self.dual_path,
            clock: self.clock,
            any_power_save: self.any_power_save,
            power_save_unread: self.power_save_unread,
            any_polluted: self.any_polluted,
            any_gaps: self.any_gaps,
            max_hours: self.max_hours,
            incidents: LayerIncidents::from_sessions(pack_rules::counted_episodes(input.sessions)),
            dns: pack_rules::DnsCauses::from_sessions(input.sessions),
            load_incidents: self.total_load_incidents,
            observer_incidents: self.total_obs_incidents,
            wifi_only_episodes: pack_rules::wifi_only_episodes(input.sessions),
            worst_signal_dbm: self.worst_signal,
            max_retry_per_min: self.max_retry_rate,
            router_resets: self.router_resets,
            has_router_telemetry: self.has_router_telemetry,
            router_audit_uptime_s: input.router_audit.and_then(|a| a.uptime_s),
            rogue_dhcp: self.dhcp_server_changed,
            loaded_rtt_peak_ms: self.loaded_rtt_peak,
            idle_rtt_ms: self.idle_rtt_med,
            evening: self.evening,
            risky_ports: risks().next().is_some(),
            high_risk_ports: risks().any(|p| p.risk == "high"),
            known_cves: input.cve.is_some_and(|c| c.total > 0),
            exploited_cves: input.cve.is_some_and(|c| c.kev_count > 0),
        }
    }

    /// Hours and the incident counts of one session.
    fn add_counts(&mut self, s: &SessionResult) {
        self.max_hours = self.max_hours.max(pack_rules::measured_hours(&s.report));
        self.total_obs_incidents += s.report.observer_incidents;
    }

    /// What one counted session says about load and cables: the count of its load drops, its
    /// idle and loaded RTT, its wired paths and their health. A polluted point gives none of these
    /// (rule M15, tasks 0415, 0416).
    fn add_load(&mut self, s: &SessionResult) {
        self.total_load_incidents += s.report.load_incidents;
        for iface in measured_paths(&s.report.ifaces) {
            match iface.role {
                Some(IfaceRole::Ethernet) => {
                    self.add_counted_wired(iface);
                    self.add_wired_rtt(iface);
                }
                Some(IfaceRole::Wifi) => self.add_wifi_rtt(iface),
                _ => {}
            }
        }
    }

    /// Power save, host pollution, gaps, router telemetry and DHCP of one session.
    fn add_observer(&mut self, s: &SessionResult) {
        if s.report.observer_findings_msg.iter().any(|m| m.code == "o_power_save") {
            self.any_power_save = true;
        }
        self.power_save_unread |= s.report.ifaces.iter().any(IfaceReport::power_save_unknown);
        // Power-save has its own warning; other host pollution (late ticks, throttling) too.
        if s.report.observer_trust.level == TrustLevel::Polluted && s.report.observer_trust.reasons.iter().any(|m| m.code != "t_power_save")
        {
            self.any_polluted = true;
        }
        // The start of the kept data adds one `monitor_gaps` line (ADR 0013 D4): it is no gap.
        let kept_line = usize::from(s.report.kept_from.is_some());
        if !s.gaps.is_empty() || s.report.monitor_gaps.len() > kept_line {
            self.any_gaps = true;
        }
        self.has_router_telemetry |= s.report.router.as_ref().is_some_and(|rr| rr.samples > 0);
        let evidence = verdict::Evidence::of_report(&s.report);
        self.router_resets += evidence.router_resets;
        self.dhcp_server_changed |= evidence.dhcp_server_changed;
    }

    /// The paths of one session. Returns whether it had a wired and a Wi-Fi path.
    fn add_ifaces(&mut self, ifaces: &[IfaceReport]) -> (bool, bool) {
        let mut s_has_wired = false;
        let mut s_has_wifi = false;
        for iface in measured_paths(ifaces) {
            match iface.role {
                Some(IfaceRole::Ethernet) => {
                    s_has_wired = true;
                    self.wired_count += 1;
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

    fn add_counted_wired(&mut self, iface: &IfaceReport) {
        self.counted_wired_paths += 1;
        if pack_rules::shows_healthy_wired(iface) {
            self.counted_healthy += 1;
        }
    }

    fn add_wired_rtt(&mut self, iface: &IfaceReport) {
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
    }

    fn add_wifi_rtt(&mut self, iface: &IfaceReport) {
        if let Some(v) = iface.loaded_net_rtt_med {
            self.loaded_rtt_peak = Some(self.loaded_rtt_peak.map_or(v, |c| c.max(v)));
        }
        if self.idle_rtt_med.is_none()
            && let Some(v) = iface.net_rtt_med
        {
            self.idle_rtt_med = Some(v);
        }
    }

    /// The outages of one counted session (`idx` in the pack) that the incident table lists.
    fn add_episodes(&mut self, idx: usize, episodes: &'a [Episode]) {
        for ep in episodes {
            if ep.origin == IncidentOrigin::Observer || is_load_provoked(ep) {
                continue;
            }
            if ep.is_network_caused() || ep.is_inconclusive() {
                // Inconclusive episodes stay in the log, marked as such. They never reach the
                // ISP, router or DNS timestamps below.
                self.unprovoked_eps.push((idx, ep));
            }
        }
    }
}

/// The clock of one session. The note `o_ntp` is a reading "not synchronised" in a part of it.
fn clock_sync(s: &SessionResult) -> ClockSync {
    let noted = s.report.observer_findings_msg.iter().any(|m| m.code == "o_ntp");
    match s.clock_synced {
        Some(false) => ClockSync::Unsynced,
        _ if noted => ClockSync::Unsynced,
        Some(true) => ClockSync::Synced,
        None => ClockSync::Unknown,
    }
}

/// The smallest tick of the sessions that measured something, and whether another of them had a
/// longer one (task 0599). When none measured: of all sessions.
fn probe_tick(sessions: &[SessionResult]) -> ProbeTick {
    let ticks = |measured: bool| -> Vec<f64> {
        let reports = sessions.iter().map(|s| &s.report).filter(|r| !measured || SessionRow::measures(r));
        reports.map(|r| r.tick_s).filter(|t| *t > 0.0).collect()
    };
    let mut all = ticks(true);
    if all.is_empty() {
        all = ticks(false);
    }
    let smallest_s = all.iter().copied().min_by(f64::total_cmp).unwrap_or(DEFAULT_TICK_S);
    ProbeTick { smallest_s, or_slower: all.iter().any(|t| *t > smallest_s) }
}

/// The start stamps of the load-provoked drops of the counted sessions, newest first: the ask says
/// that it lists the newest ones (task 0599).
fn load_stamps(sessions: &[SessionResult]) -> Vec<String> {
    let provoked = |ep: &&Episode| ep.origin != IncidentOrigin::Observer && is_load_provoked(ep);
    let mut drops: Vec<(&Episode, &SessionResult)> =
        pack_rules::counted_sessions(sessions).flat_map(|s| s.report.episodes.iter().filter(provoked).map(move |ep| (ep, s))).collect();
    drops.sort_by(|a, b| b.0.time_order(a.0));
    drops.into_iter().map(|(ep, s)| fmt_stamp(ep.start, s.report.tz())).collect()
}

/// The paths of a session that measured something: a tick or a link.
fn measured_paths(ifaces: &[IfaceReport]) -> impl Iterator<Item = &IfaceReport> {
    ifaces.iter().filter(|i| i.measured() || i.had_link)
}

#[cfg(test)]
mod power_save_tests {
    use super::*;
    use crate::model::{Envelope, HostSample, LinkState, MultiResult, PathState, ProbeResult, Record, Sample};
    use crate::{RedactionLevel, analyze};
    use pack_rules::RuledOutItem;

    fn wifi_session(power_save: Option<bool>) -> SessionResult {
        let mut a = analyze::Analyzer::new(analyze::Opts::default());
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        for i in 0..120 {
            let ts = t0 + chrono::Duration::seconds(i);
            let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
            let s = Sample {
                iface: "wlo1".into(),
                role: IfaceRole::Wifi,
                link: Some(link),
                gw: Some(ProbeResult::ok(3.0)),
                isp: None,
                net: MultiResult { ok: 3, of: 3, rtt_ms: Some(20.0), host_ms: None },
                tcp: None,
                dns: Some(ProbeResult::ok(10.0)),
                dns_class: None,
                dns_answer: None,
                dns_used: None,
                rx_delta: Some(0),
                tx_delta: Some(0),
                state: PathState::Ok,
                speedtest_active: false,
                overrun: false,
                scan_active: false,
                scan_external: None,
                t: None,
                freq_mhz: Some(5180),
                pkt_delta: None,
                v6: Default::default(),
            };
            let env = |rec| Envelope { v: 1, run: "r".into(), seq: i as u64, ts, mono_ns: i as u64 * 1_000_000_000, rec };
            a.push(&env(Record::Sample(s)));
            if i % 30 == 0 {
                let wifi_power_save = power_save.map(|on| [("wlo1".to_string(), on)].into()).unwrap_or_default();
                a.push(&env(Record::Host(HostSample { clock_synced: Some(true), wifi_power_save, ..Default::default() })));
            }
        }
        SessionResult {
            id: "S1".into(),
            label: "S1".into(),
            meta: None,
            network: Default::default(),
            clock_synced: Some(true),
            clock_jumps: 0,
            gaps: vec![],
            report: a.finish(&[]),
        }
    }

    /// A report made without the analyzer: one Wi-Fi path with link and default fields.
    fn hand_made_wifi_session() -> SessionResult {
        let mut s = wifi_session(Some(false));
        let wifi = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), had_link: true, ..Default::default() };
        s.report.ifaces = vec![wifi];
        s.report.observer_findings_msg.clear();
        s
    }

    /// Task 0544 (review 0541 f4, audit f7, review 0544 f3): power save that was never read is not
    /// "off". Only readings that say "off" rule it out; a report that does not say it read the
    /// state (hand-made, no analyzer) claims nothing.
    #[test]
    fn an_unread_power_save_state_is_not_ruled_out() {
        // (case, session, PowerSaveOff listed)
        let rows = [
            ("never read", wifi_session(None), false),
            ("read off", wifi_session(Some(false)), true),
            ("read on", wifi_session(Some(true)), false),
            ("hand-made Wi-Fi report, no reading field set", hand_made_wifi_session(), false),
        ];
        for (case, session, want) in rows {
            let sessions = [session];
            let input = SupportInput { sessions: &sessions, site: None, router_audit: None, cve: None, router_log: &[] };
            let f = PackFacts::collect(&sessions, &Redactor::new(RedactionLevel::Standard, &sessions));
            let items = pack_rules::ruled_out(&f.rule_facts(&input)).items;
            assert_eq!(items.contains(&RuledOutItem::PowerSaveOff), want, "{case}: {items:?}");
        }
    }
}

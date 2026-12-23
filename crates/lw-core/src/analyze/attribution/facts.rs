//! The input of the detective: what is known about one incident (section 3 of the design).

use super::limits;
use crate::analyze::busy::BusyRaised;
use crate::analyze::limits::tick_floor;
use crate::classify::OwnActivity;
use crate::model::{DnsClassCounts, HostAlertCause, IfaceRole};

/// Bad ticks of one episode in which the monitor or the host itself was busy: the dose of each
/// own effect. Stage `episodes` counts them tick by tick ([`OwnTicks::add`]) and the attribution
/// reads the same value, so the counters exist once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnTicks {
    /// Ticks of our own Wi-Fi scan.
    pub scan: u32,
    /// Ticks in the tail of our scan (`classify::ScanTail`).
    pub scan_tail: u32,
    /// Ticks of our own speed test.
    pub speedtest: u32,
    /// Ticks with the host's own heavy traffic, or just after it.
    pub self_traffic: u32,
    /// Ticks that the monitor loop took late.
    pub overrun: u32,
    /// The wall time that those late ticks blinded, in ms ([`OwnTicks::late_tick_s`], task 0350).
    pub overrun_ms: u64,
}

impl OwnTicks {
    /// Counts one bad tick. `late_s`: the host was late, with the tick's wall time
    /// ([`OwnTicks::late_tick_s`]).
    pub fn add(&mut self, own: OwnActivity, self_traffic: bool, late_s: Option<f64>) {
        self.scan += u32::from(own.scan);
        self.scan_tail += u32::from(own.scan_tail);
        self.speedtest += u32::from(own.speedtest);
        self.self_traffic += u32::from(self_traffic);
        if let Some(s) = late_s {
            self.overrun += 1;
            self.overrun_ms += (s.max(0.0) * 1000.0).round() as u64;
        }
    }

    /// The wall time that one late tick blinded (task 0350): the monotonic gap from the line before
    /// it in the same run (`gap_s`), at least one tick, at most
    /// `limits::OVERRUN_TICK_MAX_TICKS` ticks. A tick sends its line when its probes
    /// end, so a long probe run counts at its own tick, and each second counts once. A step of the
    /// wall clock does not move the gap (review 0350 f1). No gap (the first line of a run, a line
    /// without a monotonic time): one tick. `floor`: a known gap is at least one tick; without it
    /// (the tick right after a long bad tick, review 0350 r2 f1) the gap counts as it is.
    pub fn late_tick_s(gap_s: Option<f64>, tick_s: f64, floor: bool) -> f64 {
        let t = tick_floor(tick_s);
        let cap = limits::OVERRUN_TICK_MAX_TICKS * t;
        gap_s.map_or(t, |g| g.clamp(if floor { t } else { 0.0 }, cap))
    }
}

/// Another interface that failed during this incident.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherFailure {
    pub iface: String,
    pub role: IfaceRole,
    /// It had the host's own heavy traffic too.
    pub self_traffic: bool,
}

/// The first driver reset of the incident's interface near the incident: when, and what the
/// sensor saw (task 0334). The cause decides how late the reset may still be the cause.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriverReset {
    /// Seconds from the incident start (negative = before).
    pub offset_s: f64,
    /// What the sensor saw: `Gone` has the exact time; old session files have no cause.
    pub cause: Option<HostAlertCause>,
}

/// The DNS queries of a `dns_down` episode (task 0224): per server class, the failed router
/// queries that got SERVFAIL (review r1 f4), and the ticks in which TCP to the internet answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DnsFacts {
    pub classes: DnsClassCounts,
    pub router_servfail: u32,
    pub tcp_ok: u32,
}

/// Everything the detective needs about one incident (section 3 of the design).
#[derive(Debug, Clone)]
pub struct IncidentFacts {
    pub role: IfaceRole,
    pub duration_s: f64,
    /// Bad ticks of the episode.
    pub ticks: u32,
    pub tick_s: f64,
    /// Bad ticks with our own activity or the host's own load.
    pub own: OwnTicks,
    pub suspend_near: bool,
    /// First driver reset of this iface near the incident.
    pub driver_reset: Option<DriverReset>,
    pub throttled_near: bool,
    pub low_memory_near: bool,
    pub power_save_on: bool,
    pub other_failed: Vec<OtherFailure>,
    /// Other interfaces that had link during the incident.
    pub comparable_paths: u32,
    pub router_hit: bool,
    pub ap_disconnect: bool,
    /// ... and only a timeout says so: this host heard no answer. The access point did nothing that
    /// we know of, so a busy channel can be the reason.
    pub ap_timeout_only: bool,
    pub clock_jump_near: bool,
    pub router_reboot_near: bool,
    pub router_wan_down_near: bool,
    /// A channel change with an exact time: strong evidence of the access point side.
    pub channel_switch_near: bool,
    /// A channel change of any source, also one a poll saw: only the hint line, no AP evidence.
    pub channel_switch_hint: bool,
    pub roam_near: bool,
    pub carrier_loss_near: bool,
    /// The episode's main state was "link but no address".
    pub no_ip: bool,
    /// Median Wi-Fi signal (dBm) around the incident.
    pub signal_dbm: Option<f64>,
    /// Median channel busy (%) around the incident.
    pub busy_pct: Option<f64>,
    /// The channel was much busier than usual around the incident (`analyze::busy`, ADR 0025).
    pub busy_raised: Option<BusyRaised>,
    /// The same with every reading, also those in the time of our own load.
    pub air_full: Option<BusyRaised>,
    /// The channel was too busy, and each other path that took part is a Wi-Fi path that failed on
    /// a channel that was too busy as well, and the router answered none of them: no independent path.
    pub others_on_busy_air: bool,
    /// The session clock was not synchronized: router log lines cannot be matched in time.
    pub clock_unsynced: bool,
    /// The episode proves that it failed beyond the router: the router answered in its bad ticks
    /// (`classify::proves_beyond_router`). A weak or busy radio cannot explain it (ADR 0010).
    pub beyond_router_proven: bool,
    /// Every path failed and none proves that the router answered through the outage (`Verdict::RouterOrBeyond`): the
    /// router and the connection behind it are not separated (ADR 0027).
    pub layer_open: bool,
    /// The DNS queries of the episode by server class: only for a `dns_down` episode with classed
    /// queries (a lower layer wins, scenario 4 of task 0224).
    pub dns: Option<DnsFacts>,
}

impl IncidentFacts {
    /// An incident lasting `ticks` bad ticks of 1 s, with no host effects and no hints.
    #[cfg(test)]
    pub fn new(role: IfaceRole, ticks: u32) -> Self {
        Self {
            role,
            duration_s: f64::from(ticks),
            ticks,
            tick_s: 1.0,
            own: OwnTicks::default(),
            suspend_near: false,
            driver_reset: None,
            throttled_near: false,
            low_memory_near: false,
            power_save_on: false,
            other_failed: Vec::new(),
            comparable_paths: 0,
            router_hit: false,
            ap_disconnect: false,
            ap_timeout_only: false,
            clock_jump_near: false,
            router_reboot_near: false,
            router_wan_down_near: false,
            channel_switch_near: false,
            channel_switch_hint: false,
            roam_near: false,
            carrier_loss_near: false,
            no_ip: false,
            signal_dbm: None,
            busy_pct: None,
            busy_raised: None,
            air_full: None,
            others_on_busy_air: false,
            clock_unsynced: false,
            beyond_router_proven: false,
            layer_open: false,
            dns: None,
        }
    }
}

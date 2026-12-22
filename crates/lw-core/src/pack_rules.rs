//! The rules of a support pack: which fault the evidence shows, which asks it gives, whether the household
//! makes the evening surge, how good each point is, how ready the pack is to send and what is already ruled out (tasks 0349, 0367, ADR
//! 0001), which incident rows it keeps and which times its asks may quote (task 0369). The pack counts the facts and writes the
//! words; the decisions are here. The correlation between sessions comes from [`crate::compare`].

mod ask_times;
mod asks;
mod dns_causes;
mod evening;
mod faults;
mod host_notes;
mod layers;
pub mod limits;
mod point;
mod readiness;
mod row_order;
mod ruled_out;
mod wifi_only;

#[cfg(test)]
mod tests;

pub use ask_times::{AskEvidence, AskTimes, OutagePaths};
pub use asks::{Ask, AskKind, Audience, Severity, asks, is_risky_port, passive_scope_only};
pub use dns_causes::DnsCauses;
pub use evening::EveningSigns;
pub use faults::{FaultRules, is_healthy_wired, shows_healthy_wired};
pub use host_notes::is_finding_for;
pub use layers::{LayerIncidents, counted_episodes, counted_sessions, every_point_polluted, only_polluted_measured};
pub use point::{PointStatus, point_status};
pub use readiness::{Level, Readiness, Recipient, Redirect, Warning, measured_hours, readiness};
pub use row_order::RowOrder;
pub use ruled_out::{RuledOut, RuledOutItem, ruled_out};
pub use wifi_only::wifi_only_episodes;

/// What the sessions of a pack say about the clocks of their hosts. In order: one worse session
/// decides for the pack, so the state of a pack is the maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ClockSync {
    /// Every host clock was synchronised.
    Synced,
    /// No session says "not synchronised", but at least one did not read the NTP state.
    #[default]
    Unknown,
    /// A clock was not synchronised during a part of a session.
    Unsynced,
}

/// What a pack counted over all its sessions, as the rules read it. Incidents of the measuring
/// host are only in `observer_incidents`: no other count has them.
///
/// The cable fields count different sessions: `has_wired` counts every session, as measured;
/// `counted_wired` and `all_wired_healthy` count only the sessions of [`counted_sessions`] (no
/// polluted point). A rule that judges by a cable reads the counted ones.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleFacts {
    pub has_sessions: bool,
    /// A session measured a wired path, a polluted point too.
    pub has_wired: bool,
    /// A counted session measured a wired path.
    pub counted_wired: bool,
    pub has_wifi: bool,
    /// Every wired path of the counted sessions shows a healthy line ([`shows_healthy_wired`]). True when they
    /// have none.
    pub all_wired_healthy: bool,
    /// One session measured a wired and a Wi-Fi path.
    pub dual_path: bool,
    pub clock: ClockSync,
    pub any_power_save: bool,
    /// A session did not read the power-save state of a Wi-Fi path (task 0544).
    pub power_save_unread: bool,
    /// The host disturbed a session in another way than power save.
    pub any_polluted: bool,
    pub any_gaps: bool,
    /// The measured hours of the longest session.
    pub max_hours: f64,
    /// The network incidents by the layer they blame.
    pub incidents: LayerIncidents,
    pub load_incidents: u32,
    pub observer_incidents: u32,
    /// Network-caused Wi-Fi outages at a time a cable was measured, not beyond the radio
    /// ([`wifi_only_episodes`], task 0298).
    pub wifi_only_episodes: u32,
    pub worst_signal_dbm: Option<f64>,
    pub max_retry_per_min: Option<f64>,
    pub router_resets: u32,
    pub has_router_telemetry: bool,
    /// The router uptime (s) of the router audit, when one ran.
    pub router_audit_uptime_s: Option<u64>,
    pub rogue_dhcp: bool,
    /// The highest loaded RTT median (ms) of a path.
    pub loaded_rtt_peak_ms: Option<f64>,
    /// The idle internet RTT (ms) that the loaded peak is compared with.
    pub idle_rtt_ms: Option<f64>,
    pub evening: EveningSigns,
    /// The router audit found a risky open port ([`is_risky_port`]).
    pub risky_ports: bool,
    /// One of those ports has the risk `high`.
    pub high_risk_ports: bool,
    /// The CVE lookup found something.
    pub known_cves: bool,
    /// The CVE lookup found a known exploited vulnerability.
    pub exploited_cves: bool,
    /// The `dns` incidents by their DNS cause (task 0224).
    pub dns: DnsCauses,
}

impl RuleFacts {
    /// Only polluted points measured a cable. The words that name a cable say so (task 0414).
    #[must_use]
    pub fn cable_only_polluted(&self) -> bool {
        self.has_wired && !self.counted_wired
    }
}

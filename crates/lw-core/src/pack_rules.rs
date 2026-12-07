//! The rules of a support pack: which fault the evidence shows, which asks it gives, whether the household
//! makes the evening surge, how good each point is, how ready the pack is to send and what is already ruled out (tasks 0349, 0367, ADR
//! 0001), which incident rows it keeps and which times its asks may quote (task 0369). The pack counts the facts and writes the
//! words; the decisions are here. The correlation between sessions comes from [`crate::compare`].

mod ask_times;
mod asks;
mod evening;
mod faults;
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
pub use evening::EveningSigns;
pub use faults::{FaultRules, is_healthy_wired};
pub use point::{PointStatus, point_status};
pub use readiness::{Level, Readiness, Recipient, Redirect, Warning, measured_hours, readiness};
pub use row_order::RowOrder;
pub use ruled_out::{RuledOut, RuledOutItem, ruled_out};
pub use wifi_only::wifi_only_episodes;

/// What a pack counted over all its sessions, as the rules read it. Incidents of the measuring
/// host are only in `observer_incidents`: no other count has them.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleFacts {
    pub has_sessions: bool,
    pub has_wired: bool,
    pub has_wifi: bool,
    /// Every wired path is healthy ([`is_healthy_wired`]). True when there is no wired path.
    pub all_wired_healthy: bool,
    /// One session measured a wired and a Wi-Fi path.
    pub dual_path: bool,
    pub all_ntp_synced: bool,
    pub any_power_save: bool,
    /// The host disturbed a session in another way than power save.
    pub any_polluted: bool,
    pub any_gaps: bool,
    /// The measured hours of the longest session.
    pub max_hours: f64,
    pub network_incidents: u32,
    pub load_incidents: u32,
    pub observer_incidents: u32,
    pub router_incidents: u32,
    pub beyond_router_incidents: u32,
    pub dns_incidents: u32,
    pub wifi_incidents: u32,
    /// Network-caused Wi-Fi outages at a time a cable was measured, not beyond the radio
    /// ([`wifi_only_episodes`], task 0298).
    pub wifi_only_episodes: u32,
    pub mixed_incidents: u32,
    pub worst_signal_dbm: Option<f64>,
    pub max_retry_per_min: Option<f64>,
    pub router_resets: u32,
    pub has_router_telemetry: bool,
    /// The router uptime (s) of the router audit, when one ran.
    pub router_audit_uptime_s: Option<u64>,
    pub rogue_dhcp: bool,
    /// Incidents with the layer verdict `line_problem`.
    pub line_incidents: u32,
    /// Incidents with the layer verdict `upstream_problem`.
    pub upstream_incidents: u32,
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
}

impl RuleFacts {
    /// The incidents beyond the router that the provider's ask counts. Not `internet_problem`:
    /// the ISP hop answered.
    #[must_use]
    pub fn isp_incidents(&self) -> u32 {
        self.line_incidents + self.upstream_incidents
    }
}

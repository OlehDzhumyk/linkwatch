//! The evening surge of a pack: whether slower evenings come from the household or from upstream
//! (task 0367). The pack writes the words.

use super::counted_sessions;
use crate::analyze::SessionResult;

/// The evening findings of the counted sessions of a pack, by their message codes.
#[derive(Debug, Clone, Copy, Default)]
pub struct EveningSigns {
    speed_collapse: bool,
    rtt_spike: bool,
    lan_surge: bool,
    polluted_cable_only: bool,
}

impl EveningSigns {
    /// The signs of a pack. A polluted point neither causes nor cancels one
    /// ([`counted_sessions`], task 0413).
    #[must_use]
    pub fn from_sessions(sessions: &[SessionResult]) -> Self {
        let mut signs = Self::default();
        counted_sessions(sessions).flat_map(|s| &s.report.findings_msg).for_each(|m| signs.note(&m.code));
        signs
    }

    /// Only polluted points measured a cable: it is no proof for the provider ask (task 0415).
    pub fn only_polluted_cable(&mut self) {
        self.polluted_cable_only = true;
    }

    /// Reads one finding of a session. Other codes change nothing.
    pub fn note(&mut self, code: &str) {
        match code {
            "f_evening_speed" => self.speed_collapse = true,
            "f_evening_rtt" => self.rtt_spike = true,
            "f_lan_evening" => self.lan_surge = true,
            _ => {}
        }
    }

    fn slow(self) -> bool {
        self.speed_collapse || self.rtt_spike
    }

    /// Evenings are slower and more devices are on the LAN then: the household can be the cause.
    #[must_use]
    pub fn household_surge(self) -> bool {
        self.slow() && self.lan_surge
    }

    /// Evenings are slower with no more devices, and a cable shows it: the provider is asked.
    #[must_use]
    pub fn upstream_congestion(self, has_wired: bool) -> bool {
        self.slow() && !self.lan_surge && has_wired && !self.polluted_cable_only
    }
}

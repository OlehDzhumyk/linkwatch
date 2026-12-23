//! Which fault the evidence of a pack shows.

use super::{ClockSync, RuleFacts, limits};
use crate::analyze::IfaceReport;
use crate::compare::{CompareReport, CorrelatedKind, NetworkMatch};
use crate::limits::{is_high_retry_rate, is_weak_signal};
use crate::model::Verdict;

/// Whether a wired path is healthy.
#[must_use]
pub fn is_healthy_wired(availability_pct: f64) -> bool {
    availability_pct >= limits::HEALTHY_WIRED_PCT
}

/// Whether a wired path of a report shows a healthy line: healthy ([`is_healthy_wired`]) and
/// measured for at least [`limits::COVERAGE_MIN_CLAIM_PCT`] of the session (task 0470).
#[must_use]
pub fn shows_healthy_wired(iface: &IfaceReport) -> bool {
    is_healthy_wired(iface.availability_pct) && iface.coverage.measured_pct() >= limits::COVERAGE_MIN_CLAIM_PCT
}

/// The fault rules of a pack, judged from its facts and the comparison of its sessions.
#[derive(Debug, Clone, Copy)]
pub struct FaultRules {
    /// The sessions did not measure the same network.
    pub network_mismatch: bool,
    /// Two sessions saw an outage at the same time.
    pub shared_or_line_corr: bool,
    /// No router, upstream or DNS incident and no shared outage.
    pub no_upstream_outages: bool,
    /// Something gives a reason for Wi-Fi advice.
    pub wifi_symptoms: bool,
    /// Wi-Fi failed and the cable did not.
    pub wifi_only_fault: bool,
    /// Outages came only under load.
    pub load_only_fault: bool,
    /// Two sessions measured at the same time long enough, with synced clocks.
    pub concurrent_observers: bool,
}

impl FaultRules {
    /// `cmp` is the comparison of the sessions, when there are two or more.
    #[must_use]
    pub fn judge(f: &RuleFacts, cmp: Option<&CompareReport>) -> Self {
        let network_mismatch = cmp.is_some_and(|c| c.network_matches.iter().any(|m| m.match_kind == NetworkMatch::Different));
        let shared_or_line_corr = cmp.is_some_and(|c| c.correlated.iter().any(|ci| matches!(ci.kind, CorrelatedKind::SharedOutage)));
        let wifi_only_corr = cmp
            .is_some_and(|c| c.correlated.iter().any(|ci| matches!(ci.kind, CorrelatedKind::LocalOnly | CorrelatedKind::WifiOnlyOutage)));

        let of = |v: Verdict| f.incidents.of(v);
        let no_upstream_outages = of(Verdict::RouterProblem) == 0
            && of(Verdict::RouterOrBeyond) == 0
            && f.incidents.beyond_router() == 0
            && of(Verdict::Dns) == 0
            && !shared_or_line_corr;
        // Symptoms give Wi-Fi advice; only a network-caused Wi-Fi incident makes a Wi-Fi fault (task 0217).
        let weak_signal = f.worst_signal_dbm.is_some_and(is_weak_signal);
        let wifi_symptoms =
            of(Verdict::WifiProblem) > 0 || wifi_only_corr || weak_signal || f.max_retry_per_min.is_some_and(is_high_retry_rate);
        // A Wi-Fi incident, or a Wi-Fi outage while another session's path stayed up (a one-path
        // session names its incidents `SinglePath`), at a time no cable failed and a cable could
        // contradict it (`wifi_only_episodes`, tasks 0298, 0388).
        let wifi_failed = (of(Verdict::WifiProblem) > 0 || wifi_only_corr) && f.wifi_only_episodes > 0;
        // Mixed incidents are not upstream outages, but they say the cable failed too: not a Wi-Fi-only fault.
        let wifi_only_fault =
            !network_mismatch && f.counted_wired && f.all_wired_healthy && no_upstream_outages && of(Verdict::Mixed) == 0 && wifi_failed;
        let load_only_fault = f.incidents.total() == 0 && f.load_incidents > 0 && !shared_or_line_corr;

        let concurrent_observers = cmp.is_some_and(|c| c.overlap_hours >= limits::MIN_OVERLAP_HOURS && f.clock == ClockSync::Synced);
        Self {
            network_mismatch,
            shared_or_line_corr,
            no_upstream_outages,
            wifi_symptoms,
            wifi_only_fault,
            load_only_fault,
            concurrent_observers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::Coverage;

    #[test]
    fn a_healthy_line_needs_half_of_the_session_measured() {
        let path = |pct: f64, measured_s: u64| IfaceReport {
            availability_pct: pct,
            coverage: Coverage { span_s: 100, measured_s, no_link_s: 100 - measured_s, ..Default::default() },
            ..Default::default()
        };
        let rows = [
            ("healthy, fully measured", 100.0, 100, true),
            ("healthy, half measured", 100.0, 50, true),
            ("healthy, 49 % measured", 100.0, 49, false),
            ("not healthy, fully measured", 99.0, 100, false),
        ];
        for (name, pct, measured, want) in rows {
            assert_eq!(shows_healthy_wired(&path(pct, measured)), want, "{name}");
        }
    }
}

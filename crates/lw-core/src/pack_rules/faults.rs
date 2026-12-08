//! Which fault the evidence of a pack shows.

use super::{RuleFacts, limits};
use crate::compare::{CompareReport, CorrelatedKind, NetworkMatch};
use crate::limits::{is_high_retry_rate, is_weak_signal};
use crate::model::Verdict;

/// Whether a wired path is healthy.
#[must_use]
pub fn is_healthy_wired(availability_pct: f64) -> bool {
    availability_pct >= limits::HEALTHY_WIRED_PCT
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
        let no_upstream_outages =
            of(Verdict::RouterProblem) == 0 && f.incidents.beyond_router() == 0 && of(Verdict::Dns) == 0 && !shared_or_line_corr;
        // Symptoms give Wi-Fi advice; only a network-caused Wi-Fi incident makes a Wi-Fi fault (task 0217).
        let weak_signal = f.worst_signal_dbm.is_some_and(is_weak_signal);
        let wifi_symptoms =
            of(Verdict::WifiProblem) > 0 || wifi_only_corr || weak_signal || f.max_retry_per_min.is_some_and(is_high_retry_rate);
        // A Wi-Fi incident, or a Wi-Fi outage while another session's path stayed up (a one-path
        // session names its incidents `SinglePath`) that a cable could contradict (task 0298).
        let wifi_failed = of(Verdict::WifiProblem) > 0 || (wifi_only_corr && f.wifi_only_episodes > 0);
        // Mixed and wired incidents are not upstream outages, but they say the cable failed too: not
        // a Wi-Fi-only fault. A wired one comes when a session on the same network stayed up while a
        // cable failed (`compare::one_path::reconcile`, task 0388).
        let cable_failed = of(Verdict::Mixed) > 0 || of(Verdict::WiredProblem) > 0;
        let wifi_only_fault =
            !network_mismatch && f.has_wired && f.all_wired_healthy && no_upstream_outages && !cable_failed && wifi_failed;
        let load_only_fault = f.incidents.total() == 0 && f.load_incidents > 0 && !shared_or_line_corr;

        let concurrent_observers = cmp.is_some_and(|c| c.overlap_hours >= limits::MIN_OVERLAP_HOURS && f.all_ntp_synced);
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

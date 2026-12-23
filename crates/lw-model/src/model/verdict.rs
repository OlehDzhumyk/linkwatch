//! Names and layer groups of [`Verdict`]: the one place that says which verdicts are beyond
//! the router, so no caller keeps its own list (ADR 0009).

use super::Verdict;

impl Verdict {
    /// Every value, in declaration order.
    pub const ALL: [Verdict; 12] = [
        Verdict::AllOk,
        Verdict::WifiProblem,
        Verdict::WiredProblem,
        Verdict::RouterProblem,
        Verdict::LineProblem,
        Verdict::InternetProblem,
        Verdict::UpstreamProblem,
        Verdict::RouterOrBeyond,
        Verdict::Dns,
        Verdict::Mixed,
        Verdict::SinglePath,
        Verdict::Unknown,
    ];

    /// Name as written in JSON (snake_case), without serialising.
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::AllOk => "all_ok",
            Verdict::WifiProblem => "wifi_problem",
            Verdict::WiredProblem => "wired_problem",
            Verdict::RouterProblem => "router_problem",
            Verdict::LineProblem => "line_problem",
            Verdict::InternetProblem => "internet_problem",
            Verdict::UpstreamProblem => "upstream_problem",
            Verdict::RouterOrBeyond => "router_or_beyond",
            Verdict::Dns => "dns",
            Verdict::Mixed => "mixed",
            Verdict::SinglePath => "single_path",
            Verdict::Unknown => "unknown",
        }
    }

    /// The verdict names a failure: not `AllOk`, not `Unknown`. The one place of this rule.
    pub fn names_failure(self) -> bool {
        !matches!(self, Verdict::AllOk | Verdict::Unknown)
    }

    /// Every path reached the router and failed beyond it: the access line, the internet, or
    /// one of the two with the ISP hop unseen (`UpstreamProblem`).
    pub fn is_beyond_router(self) -> bool {
        self.locates_beyond_router() || self == Verdict::UpstreamProblem
    }

    /// A layer that one path alone can prove with the gateway evidence of its episode
    /// (`classify::one_path_verdict`, ADR 0010): beyond the router, or DNS. With one path the
    /// router itself is not excluded, so a surface that shows such a verdict of one path says so.
    pub fn provable_by_one_path(self) -> bool {
        self.is_beyond_router() || self.proves_radio_carried_traffic()
    }

    /// IP probes worked and only name resolution failed (`dns_down` on every failing path): the
    /// radio carried traffic, so the failure is no Wi-Fi fault. An answer to another host proves
    /// nothing about this host's resolver, so a concurrent session cannot move it either.
    pub fn proves_radio_carried_traffic(self) -> bool {
        self == Verdict::Dns
    }

    /// Beyond the router, and the ISP hop tells which layer: seen down (`LineProblem`) or seen
    /// up while the internet fails (`InternetProblem`).
    pub fn locates_beyond_router(self) -> bool {
        matches!(self, Verdict::LineProblem | Verdict::InternetProblem)
    }
}

#[cfg(test)]
mod tests {
    use super::Verdict::{self, InternetProblem, LineProblem, UpstreamProblem};

    #[test]
    fn beyond_router_groups() {
        let beyond: Vec<Verdict> = Verdict::ALL.into_iter().filter(|v| v.is_beyond_router()).collect();
        assert_eq!(beyond, [LineProblem, InternetProblem, UpstreamProblem]);
        let located: Vec<Verdict> = Verdict::ALL.into_iter().filter(|v| v.locates_beyond_router()).collect();
        assert_eq!(located, [LineProblem, InternetProblem]);
        let one_path: Vec<Verdict> = Verdict::ALL.into_iter().filter(|v| v.provable_by_one_path()).collect();
        assert_eq!(one_path, [LineProblem, InternetProblem, UpstreamProblem, Verdict::Dns]);
        let radio: Vec<Verdict> = Verdict::ALL.into_iter().filter(|v| v.proves_radio_carried_traffic()).collect();
        assert_eq!(radio, [Verdict::Dns]);
        let no_failure: Vec<Verdict> = Verdict::ALL.into_iter().filter(|v| !v.names_failure()).collect();
        assert_eq!(no_failure, [Verdict::AllOk, Verdict::Unknown]);
    }
}

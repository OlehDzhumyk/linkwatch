//! Classification of one sample in the live loop, with the run-wide memory of the ISP hop.
//!
//! "ISP hop known" means "the hop answered echo in this run" (ADR 0009). A hop set in the config
//! or found by discovery that never answers says nothing about the line: a failure beyond the
//! router is then `wan_down`, not `isp_down`. `--reclassify` (`analyze::reclassify`) and the
//! analyzer (`cross_path::demote_unseen_hop`) apply the same rule to recorded sessions.

use crate::classify::{DnsMemory, PathClassifier, Transition};
use crate::model::Sample;

/// The ISP hop answered echo at least once in this run (on any interface).
#[derive(Debug, Default, Clone, Copy)]
pub(in crate::run) struct IspHopSeen(bool);

impl IspHopSeen {
    pub(in crate::run) fn known(self) -> bool {
        self.0
    }
}

/// Feeds one sample to the classifier of its interface: updates the DNS memory and the ISP hop
/// memory first, then returns the instantaneous state and a debounced transition.
pub(in crate::run) fn classify_sample(
    c: &mut PathClassifier,
    dns: &mut DnsMemory,
    hop: &mut IspHopSeen,
    s: &Sample,
    at: chrono::DateTime<chrono::Utc>,
) -> (crate::model::PathState, Option<Transition>) {
    // A DNS query lost while we saturate the link (speed test) or scan off-channel is our own
    // doing: keep it in the sample, but do not let it count towards DnsDown.
    dns.record(s.dns.as_ref(), s.speedtest_active || s.scan_active, s.link.carrier);
    hop.0 |= s.isp.as_ref().is_some_and(|i| i.ok);
    c.feed(s, hop.known(), dns.for_state(), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify;
    use crate::config::Classify;
    use crate::model::{IfaceRole, LinkState, MultiResult, PathState, ProbeResult, Verdict};
    use std::net::Ipv4Addr;

    /// One tick of a path whose gateway answers. `isp`: the configured hop answered or not;
    /// `net`: the internet answered or not.
    fn sample(iface: &str, role: IfaceRole, isp: bool, net: bool) -> Sample {
        let probe = |ok: bool| if ok { ProbeResult::ok(5.0) } else { ProbeResult::fail("timeout") };
        Sample {
            iface: iface.into(),
            role,
            link: LinkState {
                present: true,
                up: true,
                carrier: true,
                ipv4: Some(Ipv4Addr::new(192, 0, 2, 5)),
                prefix_len: Some(24),
                gateway: Some(Ipv4Addr::new(192, 0, 2, 1)),
                rx_bytes: 0,
                tx_bytes: 0,
            },
            gw: Some(probe(true)),
            isp: Some(probe(isp)),
            net: MultiResult { ok: if net { 3 } else { 0 }, of: 3, rtt_ms: net.then_some(15.0) },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Unknown,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    /// Both paths run 5 good ticks, then 10 ticks without internet. `isp_ok(i)`: the hop
    /// answered at tick `i`. Returns the last instantaneous state of each path and the verdict.
    fn run(isp_ok: impl Fn(u32) -> bool) -> (PathState, PathState, Verdict) {
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let cfg = Classify { debounce_ticks: 3, window_ticks: 10, ..Classify::default() };
        let paths = [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)];
        let mut cs: Vec<_> = paths.iter().map(|_| (PathClassifier::new(cfg.clone(), t0), DnsMemory::default())).collect();
        let mut hop = IspHopSeen::default();
        let mut inst = [PathState::Unknown; 2];
        for i in 0..15 {
            let at = t0 + chrono::Duration::seconds(i64::from(i));
            for (k, ((name, role), (c, dns))) in paths.iter().zip(cs.iter_mut()).enumerate() {
                inst[k] = classify_sample(c, dns, &mut hop, &sample(name, *role, isp_ok(i), i < 5), at).0;
            }
        }
        let states: Vec<_> = paths.iter().zip(&cs).map(|((_, r), (c, _))| (*r, c.state())).collect();
        (inst[0], inst[1], classify::verdict(&states, hop.known()))
    }

    #[test]
    fn a_configured_hop_that_never_answered_gives_wan_down_and_upstream_problem() {
        assert_eq!(run(|_| false), (PathState::WanDown, PathState::WanDown, Verdict::UpstreamProblem));
    }

    #[test]
    fn a_hop_that_answered_in_this_run_and_fails_now_is_the_line() {
        assert_eq!(run(|i| i < 5), (PathState::IspDown, PathState::IspDown, Verdict::LineProblem));
    }

    #[test]
    fn a_hop_that_still_answers_puts_the_failure_beyond_the_line() {
        assert_eq!(run(|_| true), (PathState::WanDown, PathState::WanDown, Verdict::InternetProblem));
    }
}

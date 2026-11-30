//! Classification of one sample in the live loop, with the run-wide memory of the ISP hop.
//!
//! "ISP hop known" means "the hop answered echo in this run" (ADR 0009). The memory ([`IspHop`])
//! lives in `Ctx`, so a tick loop that `supervise` restarts in the same run keeps it, and it
//! belongs to one hop address: a new address from discovery is not known until it answers. A hop set in the config
//! or found by discovery that never answers says nothing about the line: a failure beyond the
//! router is then `wan_down`, not `isp_down`. `--reclassify` (`analyze::reclassify`) and the
//! analyzer (`cross_path::HopKnown`) apply the same per-run rule to recorded sessions.

use crate::classify::{DnsMemory, PathClassifier, Transition};
use crate::model::Sample;
use std::net::Ipv4Addr;

/// The ISP hop of this run: its address (config or discovery) and whether it answered echo
/// since that address was set (on any interface).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(in crate::run) struct IspHop {
    addr: Option<Ipv4Addr>,
    seen: bool,
}

impl IspHop {
    /// A hop set in the config (or none): not known until it answers.
    pub(in crate::run) fn new(addr: Option<Ipv4Addr>) -> Self {
        Self { addr, seen: false }
    }

    pub(in crate::run) fn addr(self) -> Option<Ipv4Addr> {
        self.addr
    }

    pub(in crate::run) fn known(self) -> bool {
        self.seen
    }

    /// Discovery found `addr`. A new address starts unknown: the answers of the old hop say
    /// nothing about it.
    pub(in crate::run) fn set(&mut self, addr: Ipv4Addr) {
        if self.addr != Some(addr) {
            *self = Self::new(Some(addr));
        }
    }

    /// Keeps what a tick learned on its copy `tick` (taken at the start of the tick). An answer
    /// counts only when the hop that the tick probed is still the hop: discovery can change it
    /// while the tick runs.
    pub(in crate::run) fn merge(&mut self, tick: IspHop) {
        if tick.seen && tick.addr.is_some() && tick.addr == self.addr {
            self.seen = true;
        }
    }
}

/// Feeds one sample to the classifier of its interface: updates the DNS memory and the ISP hop
/// memory first, then returns the instantaneous state and a debounced transition. `hop` is the
/// copy of the tick: the sample probed its address.
pub(in crate::run) fn classify_sample(
    c: &mut PathClassifier,
    dns: &mut DnsMemory,
    hop: &mut IspHop,
    s: &Sample,
    at: chrono::DateTime<chrono::Utc>,
) -> (crate::model::PathState, Option<Transition>) {
    // A DNS query lost while we saturate the link (speed test) or scan off-channel is our own
    // doing: keep it in the sample, but do not let it count towards DnsDown.
    dns.record(s.dns.as_ref(), s.speedtest_active || s.scan_active, s.link.carrier);
    hop.seen |= s.isp.as_ref().is_some_and(|i| i.ok);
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
        let mut hop = IspHop::new(Some(Ipv4Addr::new(198, 51, 100, 1)));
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
    fn the_hop_memory_survives_a_restarted_tick_loop_in_the_same_run() {
        let h = Ipv4Addr::new(198, 51, 100, 1);
        let shared = std::sync::RwLock::new(IspHop::new(Some(h)));
        // A tick of the first loop: the hop answers on its copy, which goes back to `Ctx`.
        let mut tick = *shared.read().unwrap();
        tick.seen = true;
        shared.write().unwrap().merge(tick);
        // `supervise` starts a new loop with the same `Ctx`: its first copy knows the hop.
        assert!(shared.read().unwrap().known());
        // A failure beyond the router is then the line, not `wan_down`.
        let cfg = Classify::default();
        let t0 = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let mut c = PathClassifier::new(cfg, t0);
        let mut copy = *shared.read().unwrap();
        let st = classify_sample(&mut c, &mut DnsMemory::default(), &mut copy, &sample("eth0", IfaceRole::Ethernet, false, false), t0).0;
        assert_eq!(st, PathState::IspDown);
    }

    #[test]
    fn a_new_hop_address_is_not_known_until_it_answers() {
        let (old, new) = (Ipv4Addr::new(198, 51, 100, 1), Ipv4Addr::new(198, 51, 100, 9));
        let mut hop = IspHop::new(Some(old));
        let mut tick = hop;
        tick.seen = true;
        hop.merge(tick);
        assert!(hop.known());
        hop.set(old);
        assert!(hop.known(), "the same address again keeps the memory");
        hop.set(new);
        assert_eq!((hop.addr(), hop.known()), (Some(new), false), "discovery changed the hop");
        // A tick that started before the change saw the old hop answer: that is not the new hop.
        hop.merge(tick);
        assert!(!hop.known());
        let mut tick = hop;
        tick.seen = true;
        hop.merge(tick);
        assert!(hop.known(), "the new hop answered");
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

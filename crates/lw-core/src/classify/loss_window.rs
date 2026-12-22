//! The loss window of one path (task 0372, arch review 10 f1): the last `window_ticks` ticks that
//! entered it, and the one set of rules for it. A late tick does not enter; a tick counts when its
//! state is `ok` or `degraded` and it is not our own activity; the router's lost probes count only
//! when a counted tick in the window answered. The live classifier ([`super::PathClassifier`]) and
//! the analyzer's own-traffic rule (`analyze::ingest`) both drive it, so they cannot disagree on
//! which ticks are in the window.

use super::limits;
use super::median;
use crate::model::{Classify as Cfg, PathState, Sample};
use std::collections::VecDeque;

/// One tick in the window.
#[derive(Debug, Clone, Copy)]
struct Obs {
    counted: bool,
    /// The host's own heavy traffic was on the tick (the analyzer knows it; live it is false).
    heavy: bool,
    /// The router ping of the tick: answered, lost, or `None` not measured (a local error that
    /// `drop_local` removed, or no gateway). Not measured is neither an answer nor loss (task 0541).
    gw: Option<bool>,
    net_fail: bool,
    gw_rtt: Option<f64>,
    net_rtt: Option<f64>,
}

/// The loss window of one path. A new run starts with a new, empty window.
#[derive(Debug, Clone)]
pub struct LossWindow {
    obs: VecDeque<Obs>,
    size: usize,
}

/// The state of a tick before the window decides `degraded`, and the load on it: our own activity
/// (speed test, scan, scan tail), a late host (overrun, or right after a long tick) and the host's
/// own heavy traffic.
#[derive(Debug, Clone, Copy)]
pub struct WindowTick {
    pub state: PathState,
    pub own: bool,
    pub late: bool,
    pub heavy: bool,
}

impl LossWindow {
    /// An empty window of `window_ticks` ticks.
    pub fn new(window_ticks: u32) -> Self {
        Self { obs: VecDeque::new(), size: window_ticks as usize }
    }

    /// Puts the tick `s` into the window. Ticks of our speed test, scan and scan tail stay in it
    /// but do not count for loss/latency: we load the link or the radio is off-channel or still
    /// coming back. A late tick does not enter it at all: its probes can have timed out on the
    /// stalled host, and an entry that does not count would push a counted tick out and shrink
    /// the evidence (tasks 0340, 0357; review r1 Gemini f7). A `degraded` state counts as `ok`:
    /// it is the window's own result.
    pub fn push(&mut self, s: &Sample, t: WindowTick) {
        if t.late {
            return;
        }
        let counted = matches!(t.state, PathState::Ok | PathState::Degraded) && !t.own;
        self.obs.push_back(Obs {
            counted,
            heavy: t.heavy,
            gw: s.gw.as_ref().map(|g| g.ok),
            net_fail: s.net.ok < s.net.of,
            gw_rtt: s.gw.as_ref().and_then(|g| g.rtt_ms),
            net_rtt: s.net.rtt_ms,
        });
        while self.obs.len() > self.size {
            self.obs.pop_front();
        }
    }

    fn counted(&self) -> impl Iterator<Item = &Obs> {
        self.obs.iter().filter(|o| o.counted)
    }

    /// A counted tick in the window answered the router ping. A router that never answers ICMP in
    /// the whole window ignores pings: its lost probes are no loss.
    fn router_answers(&self) -> bool {
        self.counted().any(|o| o.gw == Some(true))
    }

    /// Whether the counted tick `o` lost a probe that the window counts as loss: an internet
    /// target, or the router while it answers in the window (`router_answers`).
    fn lost(o: &Obs, router_answers: bool) -> bool {
        o.net_fail || (router_answers && o.gw == Some(false))
    }

    /// The window shows loss or high latency: the path is `degraded`.
    pub fn degraded(&self, cfg: &Cfg) -> bool {
        let obs: Vec<&Obs> = self.counted().collect();
        // Need a minimum of evidence before calling a path degraded.
        if obs.len() < (self.size / limits::EVIDENCE_WINDOW_DIVISOR).max(limits::MIN_EVIDENCE_TICKS) {
            return false;
        }
        let n = obs.len() as f64;
        let gw_lost = if self.router_answers() { obs.iter().filter(|o| o.gw == Some(false)).count() } else { 0 };
        let gw_loss = gw_lost as f64 / n * 100.0;
        let net_loss = obs.iter().filter(|o| o.net_fail).count() as f64 / n * 100.0;
        // net_fail counts partial loss (one of three targets). Use a reduced weight for it.
        // One lost probe in a window is noise, whatever the percentage says.
        if (gw_lost >= limits::MIN_LOST_GW_PROBES && gw_loss > cfg.degraded_loss_pct)
            || net_loss * limits::PARTIAL_LOSS_WEIGHT > cfg.degraded_loss_pct
        {
            return true;
        }
        let gw_med = median(obs.iter().filter_map(|o| o.gw_rtt));
        let net_med = median(obs.iter().filter_map(|o| o.net_rtt));
        gw_med.is_some_and(|m| m > cfg.degraded_gw_rtt_ms) || net_med.is_some_and(|m| m > cfg.degraded_net_rtt_ms)
    }

    /// The window holds a counted heavy tick that lost a probe the window counts now (task 0358,
    /// 0372; ANALYSIS-MAP D5): while it is in the window, a `degraded` state can be our own load.
    /// The router rule is the window's own, per window: a heavy tick before the first router
    /// answer counts once an answer is in the window, and no longer once no answer is left.
    /// One such tick is enough here; the window needs two lost router probes, so this can hold
    /// while the window is not degraded by the tick, never the other way.
    pub fn holds_own_loss(&self) -> bool {
        let answers = self.router_answers();
        self.counted().any(|o| o.heavy && Self::lost(o, answers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{IfaceRole, LinkState, MultiResult, ProbeResult};

    fn tick(gw: Option<bool>) -> Sample {
        Sample {
            v6: Default::default(),
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link: Some(LinkState::default()),
            gw: gw.map(|ok| if ok { ProbeResult::ok(3.0) } else { ProbeResult::fail("timeout") }),
            isp: None,
            net: MultiResult { ok: 3, of: 3, rtt_ms: Some(15.0), host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: PathState::Ok,
            speedtest_active: false,
            overrun: false,
            scan_active: false,
            scan_external: None,
            t: None,
            freq_mhz: None,
            dns_class: None,
            dns_answer: None,
            dns_used: None,
            pkt_delta: None,
        }
    }

    /// Task 0541 (audit f5): a gateway probe that was not measured (`gw: None`, a local socket
    /// error that `drop_local` removed) is no loss. Four such ticks after 26 answers do not make
    /// the path `degraded`; four lost probes (the control) do.
    #[test]
    fn an_unmeasured_gateway_probe_is_not_gateway_loss() {
        let cfg = Cfg::default();
        // (case, the gateway of the last 4 ticks, degraded)
        let rows = [("not measured", None, false), ("control: lost", Some(false), true)];
        for (case, last, want) in rows {
            let mut w = LossWindow::new(30);
            let wt = WindowTick { state: PathState::Ok, own: false, late: false, heavy: false };
            for i in 0..30 {
                w.push(&tick(if i < 26 { Some(true) } else { last }), wt);
            }
            assert_eq!(w.degraded(&cfg), want, "{case}");
        }
    }
}

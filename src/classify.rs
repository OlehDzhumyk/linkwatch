//! Turns raw per-tick observations into debounced path states and a cross-path verdict.
//! Pure logic: no IO, no clocks except the timestamps passed in. Fully unit-tested.

use crate::config::Classify as Cfg;
use crate::model::{IfaceRole, PathState, ProbeResult, Sample, Verdict};
use std::collections::VecDeque;

mod dns;
pub mod limits;

pub use dns::DnsMemory;

/// Instantaneous state from one sample, before windowing and debouncing.
/// `last_dns` is the most recent DNS result (DNS runs less often than ticks).
///
/// `gw_seen` is true when the gateway has answered ICMP at least once in this run. A gateway that
/// never answers ICMP says nothing about the LAN, so its timeout is not a `LanDown`.
pub fn instant_state(s: &Sample, isp_known: bool, last_dns: Option<&ProbeResult>, gw_seen: bool) -> PathState {
    let l = &s.link;
    if !l.present || !l.up || !l.carrier {
        return PathState::LinkDown;
    }
    if l.ipv4.is_none() || l.gateway.is_none() {
        return PathState::NoIp;
    }
    let net_ok = s.net.ok > 0 || s.tcp.as_ref().is_some_and(|t| t.ok > 0);
    let gw_ok = s.gw.as_ref().is_some_and(|g| g.ok);
    let isp_ok = s.isp.as_ref().map(|i| i.ok);
    if net_ok {
        // The path works end to end. A router that ignores ICMP is not an outage.
        if let Some(d) = last_dns
            && !d.ok {
                return PathState::DnsDown;
            }
        return PathState::Ok;
    }
    if !gw_ok && gw_seen {
        return PathState::LanDown;
    }
    match (isp_known, isp_ok) {
        (true, Some(false)) => PathState::IspDown,
        _ => PathState::WanDown,
    }
}

/// Per-tick observation kept in the sliding window for Degraded detection.
#[derive(Debug, Clone, Copy)]
struct Obs {
    counted: bool,
    gw_fail: bool,
    net_fail: bool,
    gw_rtt: Option<f64>,
    net_rtt: Option<f64>,
}

/// Debounced state machine for one interface.
#[derive(Debug)]
pub struct PathClassifier {
    cfg: Cfg,
    window: VecDeque<Obs>,
    current: PathState,
    since: chrono::DateTime<chrono::Utc>,
    candidate: Option<(PathState, u32)>,
    /// The gateway answered ICMP at least once in this run.
    gw_seen: bool,
}

/// A debounced transition.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub from: PathState,
    pub to: PathState,
    pub prev_duration_s: f64,
    pub at: chrono::DateTime<chrono::Utc>,
}

impl PathClassifier {
    pub fn new(cfg: Cfg, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self { cfg, window: VecDeque::new(), current: PathState::Unknown, since: now, candidate: None, gw_seen: false }
    }

    pub fn state(&self) -> PathState {
        self.current
    }

    pub fn since(&self) -> chrono::DateTime<chrono::Utc> {
        self.since
    }

    /// Feed one sample. Returns the instantaneous (windowed, not debounced) state
    /// and a transition if the debounced state changed.
    pub fn feed(
        &mut self,
        s: &Sample,
        isp_known: bool,
        last_dns: Option<&ProbeResult>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> (PathState, Option<Transition>) {
        self.gw_seen |= s.gw.as_ref().is_some_and(|g| g.ok);
        let base = instant_state(s, isp_known, last_dns, self.gw_seen);
        // Speed-test ticks do not count for loss/latency: we saturate the link ourselves.
        let counted = base == PathState::Ok && !s.speedtest_active && !s.scan_active;
        self.window.push_back(Obs {
            counted,
            gw_fail: !s.gw.as_ref().is_some_and(|g| g.ok),
            net_fail: s.net.ok < s.net.of,
            gw_rtt: s.gw.as_ref().and_then(|g| g.rtt_ms),
            net_rtt: s.net.rtt_ms,
        });
        while self.window.len() > self.cfg.window_ticks as usize {
            self.window.pop_front();
        }
        let inst = if base == PathState::Ok && self.degraded() { PathState::Degraded } else { base };
        // While our own speed test or Wi-Fi scan runs, failures may be caused by us: record the
        // instantaneous state in the sample, but do not move the debounced state towards a failure.
        if (s.speedtest_active || s.scan_active) && is_bad(inst) && !is_bad(self.current) {
            return (inst, None);
        }
        (inst, self.debounce(inst, now))
    }

    fn degraded(&self) -> bool {
        let obs: Vec<&Obs> = self.window.iter().filter(|o| o.counted).collect();
        // Need a minimum of evidence before calling a path degraded.
        if obs.len() < (self.cfg.window_ticks as usize / limits::EVIDENCE_WINDOW_DIVISOR).max(limits::MIN_EVIDENCE_TICKS) {
            return false;
        }
        let n = obs.len() as f64;
        // A router that never answers ICMP in the whole window ignores pings: not a loss.
        let gw_answers = obs.iter().any(|o| !o.gw_fail);
        let gw_loss = if gw_answers { obs.iter().filter(|o| o.gw_fail).count() as f64 / n * 100.0 } else { 0.0 };
        let net_loss = obs.iter().filter(|o| o.net_fail).count() as f64 / n * 100.0;
        // net_fail counts partial loss (one of three targets). Use a reduced weight for it.
        // One lost probe in a window is noise, whatever the percentage says.
        let gw_lost = obs.iter().filter(|o| o.gw_fail).count();
        if (gw_lost >= limits::MIN_LOST_GW_PROBES && gw_loss > self.cfg.degraded_loss_pct) || net_loss * limits::PARTIAL_LOSS_WEIGHT > self.cfg.degraded_loss_pct {
            return true;
        }
        let gw_med = median(obs.iter().filter_map(|o| o.gw_rtt).collect());
        let net_med = median(obs.iter().filter_map(|o| o.net_rtt).collect());
        gw_med.is_some_and(|m| m > self.cfg.degraded_gw_rtt_ms) || net_med.is_some_and(|m| m > self.cfg.degraded_net_rtt_ms)
    }

    fn debounce(&mut self, inst: PathState, now: chrono::DateTime<chrono::Utc>) -> Option<Transition> {
        if inst == self.current {
            self.candidate = None;
            return None;
        }
        let count = match self.candidate {
            Some((s, c)) if s == inst => c + 1,
            _ => 1,
        };
        // Leaving Unknown at startup needs no debounce.
        if count >= self.cfg.debounce_ticks || self.current == PathState::Unknown {
            let t = Transition {
                from: self.current,
                to: inst,
                prev_duration_s: (now - self.since).num_milliseconds() as f64 / 1000.0,
                at: now,
            };
            self.current = inst;
            self.since = now;
            self.candidate = None;
            Some(t)
        } else {
            self.candidate = Some((inst, count));
            None
        }
    }
}

/// Median of `v` without the non-finite values; `None` when no finite value is left.
pub fn median(mut v: Vec<f64>) -> Option<f64> {
    v.retain(|x| x.is_finite());
    median_of(&mut v)
}

/// Median of `v` (sorts it in place); `None` when `v` is empty. It does not filter non-finite
/// values (`f64::total_cmp` orders them); use [`median`] when the input can hold them.
pub fn median_of(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len() / 2;
    Some(if v.len().is_multiple_of(2) { (v[m - 1] + v[m]) / 2.0 } else { v[m] })
}

/// An outage is a path that has a link and an address but does not get through, or a Wi-Fi
/// path that lost association or address (that is the Wi-Fi failing).
/// A wired path without link or address (cable unplugged) is reported separately
/// (see [`is_no_link`]).
pub fn is_bad(s: PathState) -> bool {
    !matches!(s, PathState::Ok | PathState::Degraded | PathState::Unknown)
}

/// The path has no link or no address (`LinkDown` or `NoIp`), whatever its role.
pub fn lacks_link(s: PathState) -> bool {
    matches!(s, PathState::LinkDown | PathState::NoIp)
}

/// A wired path without link or address (cable not plugged). A Wi-Fi path in the same state
/// is a Wi-Fi failure, so it does not count here.
pub fn is_no_link(role: IfaceRole, s: PathState) -> bool {
    role != IfaceRole::Wifi && lacks_link(s)
}

/// Whether a path takes part in the cross-path verdict at `at`. `last_carrier` is the last time
/// the path had carrier (`None`: never in this run, so it takes no part). A path with carrier
/// takes part, and so does Wi-Fi without it. A wired path without carrier takes part only for
/// [`limits::WIRED_LINK_LOSS_WINDOW_S`] after it lost carrier. The live loop and the offline
/// analyzer both use this rule.
pub fn takes_part_in_verdict(
    role: IfaceRole,
    carrier: bool,
    last_carrier: Option<chrono::DateTime<chrono::Utc>>,
    at: chrono::DateTime<chrono::Utc>,
) -> bool {
    carrier
        || last_carrier.is_some_and(|last| role == IfaceRole::Wifi || (at - last).num_seconds() <= limits::WIRED_LINK_LOSS_WINDOW_S)
}

/// Cross-path verdict from the debounced states of all monitored interfaces.
/// A wired path without link or address (cable not plugged) cannot be compared, so it is left
/// out of the cross-path verdict. A Wi-Fi path without link or address (disassociated, no DHCP)
/// is a Wi-Fi failure and counts as bad.
///
/// `Mixed` means that the paths fail at the same time but at different layers, so no single layer
/// explains them: some paths are bad and some are fine on *both* roles, or every path is bad but
/// the deepest failures differ (for example `LanDown` on one path and `WanDown` on another).
pub fn verdict(states: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
    // Every path lost link at the same time (more than one path): the router itself.
    if states.len() >= limits::MIN_COMPARABLE_PATHS && states.iter().all(|(_, s)| lacks_link(*s)) {
        return Verdict::RouterProblem;
    }
    let known: Vec<_> = states
        .iter()
        .filter(|(r, s)| *s != PathState::Unknown && !is_no_link(*r, *s))
        .collect();
    if known.is_empty() {
        return Verdict::Unknown;
    }
    let bad: Vec<_> = known.iter().filter(|(_, s)| is_bad(*s)).collect();
    if bad.is_empty() {
        return Verdict::AllOk;
    }
    if known.len() < limits::MIN_COMPARABLE_PATHS {
        return Verdict::SinglePath;
    }
    if bad.len() < known.len() {
        let wifi_bad = bad.iter().any(|(r, _)| *r == IfaceRole::Wifi);
        let wired_bad = bad.iter().any(|(r, _)| *r != IfaceRole::Wifi);
        return match (wifi_bad, wired_bad) {
            (true, false) => Verdict::WifiProblem,
            (false, true) => Verdict::WiredProblem,
            // Both kinds of path fail while a third one is fine: no role is the culprit.
            _ => Verdict::Mixed,
        };
    }
    // Every path is bad: find where it breaks, using the deepest common failure.
    let all = |f: &dyn Fn(PathState) -> bool| bad.iter().all(|(_, s)| f(*s));
    if all(&|s| s == PathState::DnsDown) {
        return Verdict::Dns;
    }
    if all(&|s| matches!(s, PathState::LanDown | PathState::LinkDown | PathState::NoIp)) {
        // If even the cable cannot reach the router, the router (or its LAN side) is the problem.
        return Verdict::RouterProblem;
    }
    // One path reaches the router but not the ISP hop; the others fail at the ISP hop or beyond
    // it. They all point at the access line.
    if all(&|s| matches!(s, PathState::IspDown | PathState::WanDown)) {
        return if bad.iter().any(|(_, s)| *s == PathState::IspDown) || !isp_known {
            Verdict::LineProblem
        } else {
            Verdict::InternetProblem
        };
    }
    // The failures sit at different layers (router side, ISP side, DNS, ...).
    Verdict::Mixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LinkState, MultiResult};
    use std::net::Ipv4Addr;

    fn cfg() -> Cfg {
        Cfg { debounce_ticks: 3, window_ticks: 10, ..Cfg::default() }
    }
    fn t0() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }
    fn link_ok() -> LinkState {
        LinkState {
            present: true,
            up: true,
            carrier: true,
            ipv4: Some(Ipv4Addr::new(192, 168, 0, 5)),
            prefix_len: Some(24),
            gateway: Some(Ipv4Addr::new(192, 168, 0, 1)),
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }
    fn sample(gw: bool, isp: bool, net: u8) -> Sample {
        Sample {
            iface: "wlo1".into(),
            role: IfaceRole::Wifi,
            link: link_ok(),
            gw: Some(if gw { ProbeResult::ok(3.0) } else { ProbeResult::fail("timeout") }),
            isp: Some(if isp { ProbeResult::ok(10.0) } else { ProbeResult::fail("timeout") }),
            net: MultiResult { ok: net, of: 3, rtt_ms: if net > 0 { Some(15.0) } else { None } },
            tcp: None,
            dns: None,
            rx_delta: 0,
            tx_delta: 0,
            state: PathState::Unknown,
            speedtest_active: false,
            scan_active: false,
            overrun: false,
            t: None,
            freq_mhz: None,
            pkt_delta: None,
        }
    }

    #[test]
    fn a_wired_path_takes_part_only_shortly_after_it_lost_carrier() {
        let w = limits::WIRED_LINK_LOSS_WINDOW_S;
        let sec = |n: i64| t0() + chrono::Duration::seconds(n);
        // With carrier it always takes part; without carrier and never seen, it never does.
        assert!(takes_part_in_verdict(IfaceRole::Ethernet, true, None, sec(0)));
        assert!(!takes_part_in_verdict(IfaceRole::Ethernet, false, None, sec(0)));
        assert!(!takes_part_in_verdict(IfaceRole::Wifi, false, None, sec(0)));
        // Wired: inside the window yes (the edge too), after it no.
        assert!(takes_part_in_verdict(IfaceRole::Ethernet, false, Some(sec(0)), sec(w)));
        assert!(!takes_part_in_verdict(IfaceRole::Ethernet, false, Some(sec(0)), sec(w + 1)));
        // Wi-Fi without carrier is a Wi-Fi failure, however long.
        assert!(takes_part_in_verdict(IfaceRole::Wifi, false, Some(sec(0)), sec(w + 600)));
    }

    #[test]
    fn instant_states() {
        assert_eq!(instant_state(&sample(true, true, 3), true, None, true), PathState::Ok);
        assert_eq!(instant_state(&sample(false, false, 0), true, None, true), PathState::LanDown);
        assert_eq!(instant_state(&sample(true, false, 0), true, None, true), PathState::IspDown);
        assert_eq!(instant_state(&sample(true, true, 0), true, None, true), PathState::WanDown);
        assert_eq!(instant_state(&sample(true, false, 0), false, None, true), PathState::WanDown);
        // Router ignores ICMP but internet works: not an outage.
        assert_eq!(instant_state(&sample(false, true, 2), true, None, true), PathState::Ok);
        let mut s = sample(true, true, 3);
        s.link.carrier = false;
        assert_eq!(instant_state(&s, true, None, true), PathState::LinkDown);
        let mut s = sample(true, true, 3);
        s.link.ipv4 = None;
        assert_eq!(instant_state(&s, true, None, true), PathState::NoIp);
        assert_eq!(instant_state(&sample(true, true, 3), true, Some(&ProbeResult::fail("timeout")), true), PathState::DnsDown);
    }

    #[test]
    fn tcp_success_counts_as_internet() {
        let mut s = sample(true, true, 0);
        s.tcp = Some(MultiResult { ok: 1, of: 2, rtt_ms: Some(20.0) });
        assert_eq!(instant_state(&s, true, None, true), PathState::Ok);
    }

    #[test]
    fn debounce_requires_consecutive_ticks() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        // Leaves Unknown immediately.
        let (_, tr) = c.feed(&sample(true, true, 3), true, None, sec(0));
        assert_eq!(tr.unwrap().to, PathState::Ok);
        // Two bad ticks then good: no transition (blip).
        assert!(c.feed(&sample(false, false, 0), true, None, sec(1)).1.is_none());
        assert!(c.feed(&sample(false, false, 0), true, None, sec(2)).1.is_none());
        assert!(c.feed(&sample(true, true, 3), true, None, sec(3)).1.is_none());
        assert_eq!(c.state(), PathState::Ok);
        // Three bad ticks: transition recorded at the third.
        c.feed(&sample(false, false, 0), true, None, sec(4));
        c.feed(&sample(false, false, 0), true, None, sec(5));
        let tr = c.feed(&sample(false, false, 0), true, None, sec(6)).1.unwrap();
        assert_eq!((tr.from, tr.to), (PathState::Ok, PathState::LanDown));
        assert!((tr.prev_duration_s - 6.0).abs() < 1e-9);
    }

    #[test]
    fn mixed_failures_do_not_reset_wrongly() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        c.feed(&sample(true, true, 3), true, None, sec(0));
        // LanDown, WanDown, LanDown: never three equal in a row -> stays Ok.
        assert!(c.feed(&sample(false, false, 0), true, None, sec(1)).1.is_none());
        assert!(c.feed(&sample(true, true, 0), true, None, sec(2)).1.is_none());
        assert!(c.feed(&sample(false, false, 0), true, None, sec(3)).1.is_none());
        assert_eq!(c.state(), PathState::Ok);
    }

    #[test]
    fn degraded_by_loss_and_latency() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        // 20 % gateway loss (2 of 10) with internet still answering => Degraded.
        for i in 0..10 {
            c.feed(&sample(i % 5 != 0, true, 3), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Degraded);

        let mut c = PathClassifier::new(cfg(), t0());
        for i in 0..10 {
            let mut s = sample(true, true, 3);
            s.gw = Some(ProbeResult::ok(120.0));
            c.feed(&s, true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Degraded);
    }

    #[test]
    fn single_lost_gateway_ping_is_not_degraded() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        // 1 of 10 is 10 % > 2 %, but one lost probe is noise.
        for i in 0..10 {
            c.feed(&sample(i != 4, true, 3), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Ok);
    }

    #[test]
    fn gateway_never_answering_icmp_is_not_lan_down() {
        let s = sample(false, true, 0);
        assert_eq!(instant_state(&s, true, None, false), PathState::WanDown);
        assert_eq!(instant_state(&sample(false, false, 0), true, None, false), PathState::IspDown);
        assert_eq!(instant_state(&sample(false, false, 0), false, None, false), PathState::WanDown);
        // Internet ok: still Ok.
        assert_eq!(instant_state(&sample(false, true, 3), true, None, false), PathState::Ok);
        // Gateway answered before: a timeout is LanDown.
        assert_eq!(instant_state(&s, true, None, true), PathState::LanDown);

        // Through the classifier: no answer ever, internet outage => WanDown, never LanDown.
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        for i in 0..5 {
            c.feed(&sample(false, true, 3), true, None, sec(i));
        }
        for i in 5..9 {
            c.feed(&sample(false, true, 0), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::WanDown);

        // Once the gateway answers, a later timeout is LanDown again.
        let mut c = PathClassifier::new(cfg(), t0());
        c.feed(&sample(true, true, 3), true, None, sec(0));
        for i in 1..5 {
            c.feed(&sample(false, true, 0), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::LanDown);
    }

    #[test]
    fn router_ignoring_icmp_is_not_degraded() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        for i in 0..10 {
            c.feed(&sample(false, true, 3), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Ok);
    }

    #[test]
    fn speedtest_ticks_ignored_for_degraded() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        for i in 0..10 {
            let mut s = sample(true, true, 3);
            s.gw = Some(ProbeResult::ok(400.0));
            s.speedtest_active = true;
            c.feed(&s, true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Ok);
    }

    #[test]
    fn own_speed_test_or_scan_does_not_open_an_outage() {
        let mut c = PathClassifier::new(cfg(), t0());
        let sec = |n| t0() + chrono::Duration::seconds(n);
        c.feed(&sample(true, true, 3), true, None, sec(0));
        for i in 1..10 {
            let mut s = sample(false, false, 0);
            s.speedtest_active = i < 5;
            s.scan_active = i >= 5;
            assert!(c.feed(&s, true, None, sec(i)).1.is_none(), "tick {i}");
        }
        assert_eq!(c.state(), PathState::Ok);
        // The same failure without our own activity is an outage after the debounce.
        for i in 10..13 {
            c.feed(&sample(false, false, 0), true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::LanDown);
        // An outage that is already open is not hidden by a later speed test.
        let mut s = sample(false, false, 0);
        s.speedtest_active = true;
        c.feed(&s, true, None, sec(13));
        assert_eq!(c.state(), PathState::LanDown);
    }

    #[test]
    fn partial_internet_loss_weighs_half() {
        let sec = |n| t0() + chrono::Duration::seconds(n);
        // One of three internet targets lost on every tick: net loss 100 %, weighed 50 %.
        let partial = || {
            let mut s = sample(true, true, 2);
            s.net.rtt_ms = Some(15.0);
            s
        };
        let state_with = |degraded_loss_pct: f64| {
            let mut c = PathClassifier::new(Cfg { degraded_loss_pct, ..cfg() }, t0());
            for i in 0..10 {
                c.feed(&partial(), true, None, sec(i));
            }
            c.state()
        };
        assert_eq!(state_with(49.0), PathState::Degraded);
        assert_eq!(state_with(50.0), PathState::Ok, "50 % weighed loss is not above a 50 % limit");
    }

    #[test]
    fn a_window_with_too_few_counted_ticks_is_never_degraded() {
        let sec = |n| t0() + chrono::Duration::seconds(n);
        // Window of 4 ticks: below the minimum evidence, however bad the router looks.
        let mut c = PathClassifier::new(Cfg { window_ticks: 4, ..cfg() }, t0());
        for i in 0..8 {
            let mut s = sample(true, true, 3);
            s.gw = Some(ProbeResult::ok(400.0));
            c.feed(&s, true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Ok);
        // The same ticks in a window of the minimum size are degraded.
        let mut c = PathClassifier::new(Cfg { window_ticks: limits::MIN_EVIDENCE_TICKS as u32, ..cfg() }, t0());
        for i in 0..8 {
            let mut s = sample(true, true, 3);
            s.gw = Some(ProbeResult::ok(400.0));
            c.feed(&s, true, None, sec(i));
        }
        assert_eq!(c.state(), PathState::Degraded);
    }

    #[test]
    fn two_lost_router_probes_are_enough_for_router_loss_but_one_is_not() {
        let sec = |n| t0() + chrono::Duration::seconds(n);
        let run = |lost: usize| {
            let mut c = PathClassifier::new(cfg(), t0());
            for i in 0..10usize {
                c.feed(&sample(i >= lost, true, 3), true, None, sec(i as i64));
            }
            c.state()
        };
        assert_eq!(run(limits::MIN_LOST_GW_PROBES - 1), PathState::Ok);
        assert_eq!(run(limits::MIN_LOST_GW_PROBES), PathState::Degraded);
    }

    #[test]
    fn verdicts() {
        use IfaceRole::*;
        use PathState::*;
        assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, Ok)], true), Verdict::AllOk);
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, Ok)], true), Verdict::WifiProblem);
        assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LinkDown)], true), Verdict::AllOk);
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, NoIp)], true), Verdict::SinglePath);
        assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LanDown)], true), Verdict::WiredProblem);
        assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, LinkDown)], true), Verdict::RouterProblem);
        // Wi-Fi disassociated while the cable works: a Wi-Fi problem, not all OK.
        assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, Ok)], true), Verdict::WifiProblem);
        assert_eq!(verdict(&[(Wifi, NoIp), (Ethernet, Ok)], true), Verdict::WifiProblem);
        // Cable unplugged and Wi-Fi drops: one comparable path only.
        assert_eq!(verdict(&[(Wifi, LinkDown), (Ethernet, NoIp), (Ethernet, Ok)], true), Verdict::WifiProblem);
        assert_eq!(verdict(&[(Ethernet, LinkDown)], true), Verdict::Unknown);
        assert_eq!(verdict(&[(Wifi, IspDown), (Ethernet, IspDown)], true), Verdict::LineProblem);
        // The router is unreachable over Wi-Fi but reachable over the cable: two layers.
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, IspDown)], true), Verdict::Mixed);
        assert_eq!(verdict(&[(Wifi, WanDown), (Ethernet, WanDown)], true), Verdict::InternetProblem);
        assert_eq!(verdict(&[(Wifi, WanDown), (Ethernet, WanDown)], false), Verdict::LineProblem);
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LanDown)], true), Verdict::RouterProblem);
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LinkDown)], true), Verdict::SinglePath);
        assert_eq!(verdict(&[(Wifi, DnsDown), (Ethernet, DnsDown)], true), Verdict::Dns);
        assert_eq!(verdict(&[(Wifi, LanDown)], true), Verdict::SinglePath);
        assert_eq!(verdict(&[(Wifi, Unknown), (Ethernet, Unknown)], true), Verdict::Unknown);
        assert_eq!(verdict(&[(Wifi, Degraded), (Ethernet, Ok)], true), Verdict::AllOk);
    }

    /// Verdict for every pair (Wi-Fi state, wired state). Rows: Wi-Fi state. Columns: wired state.
    /// Order of both: Ok, LinkDown, NoIp, LanDown, IspDown, WanDown, DnsDown, Degraded, Unknown.
    ///
    /// Non-obvious rows (letters: O ok, K link down, N no ip, A lan down, I isp down, W wan down,
    /// D dns down, G degraded, U unknown):
    /// - A wired path without link or address (K, N) is left out as "cable not plugged". With a
    ///   good Wi-Fi it gives `AllOk`; with a failing Wi-Fi only one comparable path is left, so
    ///   `SinglePath`. With an unknown Wi-Fi nothing is left: `Unknown`.
    /// - Both paths without link or address (K/N with K/N): `RouterProblem` (all lost link).
    /// - Wi-Fi K/N with a wired path that fails at A: every path is near the LAN: `RouterProblem`.
    /// - Wi-Fi K/N with a wired I, W or D: the Wi-Fi hop and the cable fail at different layers:
    ///   `Mixed`. Wi-Fi without link is not the same fault as the line.
    /// - A with A: both cannot reach the router: `RouterProblem`. A with I, W or D: the router
    ///   answers on one path only: `Mixed` (A with I was `LineProblem` before this rule).
    /// - I with I, I with W: ISP hop down on at least one path, the rest beyond it: `LineProblem`.
    /// - W with W: `InternetProblem` when the ISP hop is known and answers, else `LineProblem`.
    /// - D with D: `Dns`. D with I or W: IP traffic works on one path and not on the other:
    ///   `Mixed`.
    /// - Degraded (G) is not bad: G with a bad path blames the bad role; G with G or O is `AllOk`.
    /// - Unknown (U) paths are left out, like an unplugged cable: one bad path is `SinglePath`,
    ///   no bad path is `AllOk` (with a known path) or `Unknown` (without one).
    #[test]
    fn verdict_for_every_pair_of_states() {
        use IfaceRole::{Ethernet, Wifi};
        use PathState::*;
        use Verdict::{AllOk, Dns as DnsV, InternetProblem as Net, LineProblem as Line, Mixed, RouterProblem as Router, SinglePath as Single, WifiProblem as WifiV, WiredProblem as Wired};
        const U: Verdict = Verdict::Unknown;
        let states = [Ok, LinkDown, NoIp, LanDown, IspDown, WanDown, DnsDown, Degraded, PathState::Unknown];
        // `W/W` is written as `Net` here and becomes `Line` when the ISP hop is unknown.
        #[rustfmt::skip]
        let table: [[Verdict; 9]; 9] = [
            //            O       K       N       A       I       W       D       G       U
            /* Wi O */ [AllOk,  AllOk,  AllOk,  Wired,  Wired,  Wired,  Wired,  AllOk,  AllOk],
            /* Wi K */ [WifiV,  Router, Router, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
            /* Wi N */ [WifiV,  Router, Router, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
            /* Wi A */ [WifiV,  Single, Single, Router, Mixed,  Mixed,  Mixed,  WifiV,  Single],
            /* Wi I */ [WifiV,  Single, Single, Mixed,  Line,   Line,   Mixed,  WifiV,  Single],
            /* Wi W */ [WifiV,  Single, Single, Mixed,  Line,   Net,    Mixed,  WifiV,  Single],
            /* Wi D */ [WifiV,  Single, Single, Mixed,  Mixed,  Mixed,  DnsV,   WifiV,  Single],
            /* Wi G */ [AllOk,  AllOk,  AllOk,  Wired,  Wired,  Wired,  Wired,  AllOk,  AllOk],
            /* Wi U */ [AllOk,  U,      U,      Single, Single, Single, Single, AllOk,  U],
        ];
        for (i, wifi) in states.iter().enumerate() {
            for (j, wired) in states.iter().enumerate() {
                for isp_known in [true, false] {
                    let mut want = table[i][j];
                    if want == Net && !isp_known {
                        want = Line;
                    }
                    assert_eq!(verdict(&[(Wifi, *wifi), (Ethernet, *wired)], isp_known), want, "wifi {wifi:?}, wired {wired:?}, isp_known {isp_known}");
                }
            }
        }
    }

    #[test]
    fn mixed_when_both_roles_fail_next_to_a_good_path() {
        use IfaceRole::*;
        use PathState::*;
        // Wi-Fi and one cable fail, a second cable is fine: neither role is the culprit.
        assert_eq!(verdict(&[(Wifi, LanDown), (Ethernet, LanDown), (Ethernet, Ok)], true), Verdict::Mixed);
        // Only the cables fail while Wi-Fi is fine: still a wired problem.
        assert_eq!(verdict(&[(Wifi, Ok), (Ethernet, LanDown), (Ethernet, WanDown)], true), Verdict::WiredProblem);
    }

    #[test]
    fn median_works() {
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), Some(2.5));
        assert_eq!(median(vec![f64::NAN, 1.0]), Some(1.0));
    }
}

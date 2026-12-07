//! Turns raw per-tick observations into debounced path states and a cross-path verdict.
//! Pure logic: no IO, no clocks except the timestamps passed in. Fully unit-tested.

use crate::model::Classify as Cfg;
use crate::model::{IfaceRole, PathState, ProbeResult, Sample, Verdict};
use std::collections::VecDeque;

mod dns;
mod evidence;
mod late;
pub mod limits;
mod scan_tail;

use dns::DnsMemory;
pub use evidence::{EvidenceTick, GatewayEvidence, OutageEvidence, one_path_verdict, proves_beyond_router, router_answered};
pub use late::{Late, LateTrack, after_long_run, discounted};
pub use scan_tail::{OwnActivity, ScanTail};

/// Instantaneous state from one sample, before windowing and debouncing.
/// `last_dns` is the most recent DNS result (DNS runs less often than ticks).
///
/// `gw_seen` is true when the gateway has answered ICMP at least once in this run. A gateway that
/// never answers ICMP says nothing about the LAN, so its timeout is not a `LanDown`.
pub(crate) fn instant_state(s: &Sample, isp_known: bool, last_dns: Option<&ProbeResult>, gw_seen: bool) -> PathState {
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
            && !d.ok
        {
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

/// A recorded `IspDown` taken while the ISP hop was not known (it had not answered yet) is a
/// `WanDown`: the same rule as [`instant_state`], for states recorded by an older version that
/// counted a configured hop as known (ADR 0009).
pub(crate) fn without_unseen_hop(state: PathState, isp_known: bool) -> PathState {
    if state == PathState::IspDown && !isp_known { PathState::WanDown } else { state }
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

impl Obs {
    /// The probes of the tick `s`, not yet counted.
    fn of(s: &Sample) -> Self {
        Self {
            counted: false,
            gw_fail: !s.gw.as_ref().is_some_and(|g| g.ok),
            net_fail: s.net.ok < s.net.of,
            gw_rtt: s.gw.as_ref().and_then(|g| g.rtt_ms),
            net_rtt: s.net.rtt_ms,
        }
    }
}

/// Whether the tick `s` lost a probe that the loss window can count as loss
/// ([`PathClassifier`]'s `degraded`): an internet target, or the router once it has answered ICMP
/// in this run (`gw_seen`). A router that never answers ICMP, or is not probed, is no loss. The
/// window is stricter for the router (it must have answered in the window, and two lost probes
/// count), so a tick can be loss here and none in the window, never the other way.
pub(crate) fn window_loss(s: &Sample, gw_seen: bool) -> bool {
    let o = Obs::of(s);
    o.net_fail || (gw_seen && o.gw_fail)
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
    /// The one scan tail of the path: the DNS memory and the classifier both take its result.
    scan_tail: ScanTail,
    /// Our own activity (speed test, scan, scan tail) was in the last tick fed.
    own: bool,
    /// The tick times of the path: the tick right after a long tick is late (task 0357).
    late: LateTrack,
    dns: DnsMemory,
    /// The evidence of the current outage, by the one counter of the analyzer's episodes
    /// (ADR 0010).
    outage: OutageEvidence,
    /// The path had link in this run, as the analyzer decides it (`analyze::ingest`): carrier, or
    /// a tick with link and address. A Wi-Fi without it yet is no outage ([`is_no_link_tick`]).
    linked: bool,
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
        let outage = OutageEvidence::new(cfg.debounce_ticks);
        Self {
            cfg,
            window: VecDeque::new(),
            current: PathState::Unknown,
            since: now,
            candidate: None,
            gw_seen: false,
            scan_tail: ScanTail::default(),
            own: false,
            late: LateTrack::default(),
            dns: DnsMemory::default(),
            outage,
            linked: false,
        }
    }

    /// The evidence of the current outage of the path, for the live verdict ([`VerdictPath`]).
    /// The offline analyzer counts the same per episode (stage `episodes`).
    pub fn gateway_evidence(&self) -> GatewayEvidence {
        self.outage.gateway()
    }

    pub fn state(&self) -> PathState {
        self.current
    }

    pub fn since(&self) -> chrono::DateTime<chrono::Utc> {
        self.since
    }

    /// Our own activity ([`OwnActivity::any`]) was in the last tick fed: the live hold reads it
    /// (task 0343), so a failure of our own scan or speed test is no evidence of an outage.
    pub fn own_activity(&self) -> bool {
        self.own
    }

    /// Feed one sample. Returns the instantaneous (windowed, not debounced) state
    /// and a transition if the debounced state changed. Call it on every tick of the path, in
    /// time order: the live loop and `--reclassify` both do, so they agree.
    ///
    /// The monitor's own activity in the tick and the lateness of the host ([`Late::host_late`]:
    /// overrun, or the tick right after a long tick, the one rule of the live hold and the
    /// analyzer; task 0357) are computed once here. The DNS memory, the loss window and the outage
    /// evidence all take them ([`discounted`]): a DNS query lost in such a tick does not count
    /// ([`DnsMemory::record`]).
    pub fn feed(&mut self, s: &Sample, isp_known: bool, now: chrono::DateTime<chrono::Utc>) -> (PathState, Option<Transition>) {
        let own = self.scan_tail.feed(s, now).any();
        let late = self.late.feed(s, self.cfg.tick_s).0.host_late();
        self.own = own;
        self.dns.record(s, discounted(own, late));
        self.gw_seen |= s.gw.as_ref().is_some_and(|g| g.ok);
        let base = instant_state(s, isp_known, self.dns.for_state(), self.gw_seen);
        self.note_window(s, base, own, late);
        let inst = if base == PathState::Ok && self.degraded() { PathState::Degraded } else { base };
        self.linked |= has_link(s.link.carrier, inst);
        if !is_no_link_tick(s.role, inst, self.linked) {
            self.outage.end_if_stale(now, self.cfg.merge_gap_s);
            // A late tick is no evidence, as our own activity (tasks 0340, 0357).
            self.outage.add(EvidenceTick { at: now, state: inst, answered: router_answered(s), discounted: discounted(own, late) });
        }
        // While our own speed test or Wi-Fi scan runs, failures may be caused by us: record the
        // instantaneous state in the sample, but do not move the debounced state to a failure or
        // to another failure, and do not let a candidate count across our ticks (review 0316
        // R2-1). A recovery during our activity still counts.
        if own && is_bad(inst) {
            self.candidate = None;
            return (inst, None);
        }
        (inst, self.debounce(inst, now))
    }

    /// Puts the tick into the loss window. Ticks of our speed test, scan and scan tail stay in it
    /// but do not count for loss/latency: we load the link or the radio is off-channel or still
    /// coming back. A late tick (`late`: overrun, or right after a long tick) does not enter it at
    /// all: its probes can have timed out on the stalled host, and an entry that does not count
    /// would push a counted tick out and shrink the evidence (tasks 0340, 0357; review r1 Gemini
    /// f7).
    fn note_window(&mut self, s: &Sample, base: PathState, own: bool, late: bool) {
        if late {
            return;
        }
        self.window.push_back(Obs { counted: base == PathState::Ok && !own, ..Obs::of(s) });
        while self.window.len() > self.cfg.window_ticks as usize {
            self.window.pop_front();
        }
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
        if (gw_lost >= limits::MIN_LOST_GW_PROBES && gw_loss > self.cfg.degraded_loss_pct)
            || net_loss * limits::PARTIAL_LOSS_WEIGHT > self.cfg.degraded_loss_pct
        {
            return true;
        }
        let gw_med = median(obs.iter().filter_map(|o| o.gw_rtt));
        let net_med = median(obs.iter().filter_map(|o| o.net_rtt));
        gw_med.is_some_and(|m| m > self.cfg.degraded_gw_rtt_ms) || net_med.is_some_and(|m| m > self.cfg.degraded_net_rtt_ms)
    }

    fn debounce(&mut self, inst: PathState, now: chrono::DateTime<chrono::Utc>) -> Option<Transition> {
        if inst == self.current {
            self.candidate = None;
            return None;
        }
        let count = match self.candidate {
            Some((s, c)) if s == inst || self.is_recovery(s, inst) => c + 1,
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

    /// The candidate `cand` and the tick `inst` are both good (`ok` or `degraded`) while the
    /// debounced state is bad: one recovery, so they count together (task 0343 f3). A switch
    /// between `ok` and `degraded` is no evidence of the outage; it must not start the count of
    /// good ticks again (after a host stall it kept the stall in the paths past the settle window
    /// of the live hold). The transition goes to the state of the last tick. Bad states still
    /// need `debounce_ticks` equal ticks.
    fn is_recovery(&self, cand: PathState, inst: PathState) -> bool {
        let good = |s| matches!(s, PathState::Ok | PathState::Degraded);
        is_bad(self.current) && good(cand) && good(inst)
    }
}

/// Median of the finite values of `v`; `None` when no finite value is left. The only median in
/// the crate: a NaN or an infinity (a broken sample) never moves it.
pub fn median(v: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<f64> = v.into_iter().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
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

/// A wired path without link or address (cable not plugged). A Wi-Fi path in the same state
/// is a Wi-Fi failure, so it does not count here.
pub fn is_no_link(role: IfaceRole, s: PathState) -> bool {
    role != IfaceRole::Wifi && s.lacks_link()
}

/// The path has link in this tick: carrier, or a state with link and address (a recording
/// without carrier data still has those). A path linked once in a run is "linked in the run" of
/// [`is_no_link_tick`]; the live classifier, the analyzer and the run summary decide it by this.
pub fn has_link(carrier: bool, s: PathState) -> bool {
    carrier || !s.lacks_link()
}

/// A tick that the offline analyzer counts as no link (not measured, no outage): a wired path
/// without link or address, or a Wi-Fi path without them that had no link yet in this run
/// (`linked_in_run`). A Wi-Fi that never associated takes no part, as in the live loop
/// ([`takes_part_in_verdict`]); after it had link, losing it is a Wi-Fi failure.
pub fn is_no_link_tick(role: IfaceRole, s: PathState, linked_in_run: bool) -> bool {
    is_no_link(role, s) || (role == IfaceRole::Wifi && s.lacks_link() && !linked_in_run)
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
    carrier || last_carrier.is_some_and(|last| role == IfaceRole::Wifi || (at - last).num_seconds() <= limits::WIRED_LINK_LOSS_WINDOW_S)
}

/// One path in the cross-path verdict: its role, its debounced state and the evidence of its
/// current episode ([`GatewayEvidence`]; only a path alone reads it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerdictPath {
    pub role: IfaceRole,
    pub state: PathState,
    pub gateway: GatewayEvidence,
}

impl VerdictPath {
    /// A path without evidence: alone, it names no layer.
    pub fn new(role: IfaceRole, state: PathState) -> Self {
        Self { role, state, gateway: GatewayEvidence::NONE }
    }
}

/// [`verdict_of`] for paths without evidence: one failing path alone is `SinglePath`.
pub fn verdict(states: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
    let paths: Vec<VerdictPath> = states.iter().map(|(r, s)| VerdictPath::new(*r, *s)).collect();
    verdict_of(&paths, isp_known)
}

/// More than one path takes part (`paths`), and every one of them lacks link or address
/// (`all_lack_link`): the router itself. The one rule for the cross-path verdict
/// ([`verdict_of`]) and for the class of a live tick (task 0343).
pub fn lost_link_on_every_path(paths: usize, all_lack_link: bool) -> bool {
    paths >= limits::MIN_COMPARABLE_PATHS && all_lack_link
}

/// Exactly one path takes part in the verdict ([`PathState::is_comparable`]): a layer of the
/// verdict comes from that path alone, and the router itself is not excluded (ADR 0010).
pub fn one_path(paths: &[VerdictPath]) -> bool {
    paths.iter().filter(|p| p.state.is_comparable(p.role)).count() == limits::ONE_PATH_COUNT
}

/// Cross-path verdict from the debounced states of all monitored interfaces. The live loop and
/// the offline analyzer (stage `cross_path`) both call it, so one rule decides both.
/// A wired path without link or address (cable not plugged) cannot be compared, so it is left
/// out of the cross-path verdict. A Wi-Fi path without link or address (disassociated, no DHCP)
/// is a Wi-Fi failure and counts as bad.
///
/// `Mixed` means that the paths fail at the same time but at different layers, so no single layer
/// explains them: some paths are bad and some are fine on *both* roles, or every path is bad but
/// the deepest failures differ (for example `LanDown` on one path and `WanDown` on another).
///
/// One failing path left alone names a layer only with the evidence of its episode (`alone`).
pub fn verdict_of(paths: &[VerdictPath], isp_known: bool) -> Verdict {
    // Every path lost link at the same time (more than one path): the router itself.
    if lost_link_on_every_path(paths.len(), paths.iter().all(|p| p.state.lacks_link())) {
        return Verdict::RouterProblem;
    }
    let known: Vec<&VerdictPath> = paths.iter().filter(|p| p.state.is_comparable(p.role)).collect();
    if known.is_empty() {
        return Verdict::Unknown;
    }
    if !known.iter().any(|p| is_bad(p.state)) {
        return Verdict::AllOk;
    }
    if known.len() < limits::MIN_COMPARABLE_PATHS {
        return alone(known[0], paths, isp_known);
    }
    let states: Vec<(IfaceRole, PathState)> = known.iter().map(|p| (p.role, p.state)).collect();
    compared(&states, isp_known)
}

/// The verdict of one failing path `p` with no other path to compare ([`one_path_verdict`]). A
/// wired path without link among `paths` took part all the same: the caller passes it only
/// within [`limits::WIRED_LINK_LOSS_WINDOW_S`] of its carrier loss ([`takes_part_in_verdict`]).
/// A cable that lost link with the outage witnesses against the router, so the one path is no
/// proof of a layer beyond it: `SinglePath`.
fn alone(p: &VerdictPath, paths: &[VerdictPath], isp_known: bool) -> Verdict {
    if paths.iter().any(|o| is_no_link(o.role, o.state)) { Verdict::SinglePath } else { one_path_verdict(p.state, p.gateway, isp_known) }
}

/// The verdict of two or more known paths, at least one of them bad.
fn compared(known: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
    let bad: Vec<_> = known.iter().filter(|(_, s)| is_bad(*s)).collect();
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
    if all(&|s| matches!(s, PathState::IspDown | PathState::WanDown)) {
        return beyond_router(bad.iter().any(|(_, s)| *s == PathState::IspDown), isp_known);
    }
    // The failures sit at different layers (router side, ISP side, DNS, ...).
    Verdict::Mixed
}

/// Every failing path reaches the router and fails beyond it. Only the ISP hop tells the line
/// from the internet: seen down on one path (`isp_down`), the line; seen and answering, the
/// internet; never seen, neither can be named (ADR 0009).
fn beyond_router(isp_down: bool, isp_known: bool) -> Verdict {
    if isp_down {
        Verdict::LineProblem
    } else if isp_known {
        Verdict::InternetProblem
    } else {
        Verdict::UpstreamProblem
    }
}

#[cfg(test)]
mod tests;

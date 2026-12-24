//! Turns raw per-tick observations into debounced path states and a cross-path verdict.
//! Pure logic: no IO, no clocks except the timestamps passed in. Fully unit-tested.

use crate::model::Classify as Cfg;
use crate::model::{IfaceRole, PathState, ProbeResult, Sample};

mod coverage;
mod cross_path;
mod debounce;
mod dns;
mod evidence;
mod late;
pub mod limits;
mod link_facts;
mod loss_window;
mod moment;
mod scan_tail;
mod shared_answer;

pub use coverage::{TickClass, tick_class};
use cross_path::beyond_router;
pub use cross_path::{VerdictPath, lost_link_on_every_path, one_path, part_proven, takes_part_in_verdict, verdict, verdict_of};
pub use debounce::Debounce;
use dns::DnsMemory;
pub use dns::internet_down;
pub use evidence::{
    EvidenceTick, GatewayEvidence, HopTick, OutageEvidence, OutageRun, one_path_verdict, proves_beyond_router, router_answered,
};
pub use late::{Late, LateTrack, after_long_run, discounted};
pub use link_facts::{VerdictMember, carrier_of, internet_answered, is_blind};
pub use loss_window::{LossWindow, WindowTick};
pub use moment::Moment;
pub use scan_tail::{OwnActivity, ScanTail};
pub use shared_answer::{RouterAddr, TickNote, share_tick};

/// Instantaneous state from one sample, before windowing and debouncing.
/// `last_dns` is the most recent DNS result (DNS runs less often than ticks).
///
/// `gw_seen` is true when the gateway has answered ICMP at least once in this run. A gateway that
/// never answers ICMP says nothing about the LAN, so its timeout is not a `LanDown`.
///
/// A probe that failed on the host is not in the sample (ADR 0012 rule 7, task 0500). With no
/// internet probe left (no ICMP target, no TCP target) no layer can be named: `Unknown`, not an
/// outage. A gateway not measured (`gw: None`) is never a `LanDown`.
///
/// A link that nobody read (`link: None`) is not a link down: an answer from the internet gives the
/// normal state, and without one the state is `Unknown`. The probes can have failed because there is
/// no link, so no layer can be named ([`is_blind`]).
pub(crate) fn instant_state(s: &Sample, isp_known: bool, last_dns: Option<&ProbeResult>, gw_seen: bool) -> PathState {
    if let Some(l) = &s.link {
        if !l.present || !l.up || !l.carrier {
            return PathState::LinkDown;
        }
        if l.ipv4.is_none() || l.gateway.is_none() {
            return PathState::NoIp;
        }
    }
    if is_blind(s) || (s.net.of == 0 && s.tcp.as_ref().is_none_or(|t| t.of == 0)) {
        return PathState::Unknown;
    }
    let net_ok = internet_answered(s);
    let gw_failed = s.gw.as_ref().is_some_and(|g| !g.ok);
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
    if gw_failed && gw_seen {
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

/// Debounced state machine for one interface.
#[derive(Debug)]
pub struct PathClassifier {
    cfg: Cfg,
    window: LossWindow,
    /// The debounced state ([`Debounce`]: the one rule, task 0394).
    debounce: Debounce,
    /// When the debounced state began.
    since: Moment,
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
    /// How long `from` lasted, a sleep of the host included ([`Moment::since`]).
    pub prev_duration_s: f64,
    pub at: chrono::DateTime<chrono::Utc>,
}

impl PathClassifier {
    pub fn new(cfg: Cfg, now: impl Into<Moment>) -> Self {
        let outage = OutageEvidence::new(cfg.debounce_ticks);
        let window = LossWindow::new(cfg.window_ticks);
        let debounce = Debounce::new(cfg.debounce_ticks);
        Self {
            cfg,
            window,
            debounce,
            since: now.into(),
            gw_seen: false,
            scan_tail: ScanTail::default(),
            own: false,
            late: LateTrack::default(),
            dns: DnsMemory::default(),
            outage,
            linked: false,
        }
    }

    /// The same, with a hold of `ticks` mid-run `Unknown` ticks ([`Debounce::with_unknown_hold`],
    /// [`limits::unknown_hold_ticks`]). The live loop sets it from the TCP period; the
    /// reclassifier keeps the default (it records only the instant state).
    pub fn with_unknown_hold(mut self, ticks: u32) -> Self {
        self.debounce = self.debounce.with_unknown_hold(ticks);
        self
    }

    /// The evidence of the current outage of the path, for the live verdict ([`VerdictPath`]).
    /// The offline analyzer counts the same per episode (stage `episodes`).
    pub fn gateway_evidence(&self) -> GatewayEvidence {
        self.outage.gateway()
    }

    /// The counter behind [`Self::gateway_evidence`]: the caller shares each tick of the path with
    /// the other paths ([`share_tick`]).
    pub fn evidence_mut(&mut self) -> &mut OutageEvidence {
        &mut self.outage
    }

    /// The run of bad ticks of the current outage, by the same rule as the analyzer's episode:
    /// it starts at the first bad tick with link ([`has_link`], [`is_no_link_tick`]) and ends at
    /// a tick with link more than the merge gap after its last bad tick. The live open run reads
    /// it (task 0402).
    pub fn outage_run(&self) -> Option<OutageRun> {
        self.outage.run()
    }

    pub fn state(&self) -> PathState {
        self.debounce.state()
    }

    pub fn since(&self) -> chrono::DateTime<chrono::Utc> {
        self.since.at
    }

    /// Our own activity ([`OwnActivity::any`]) was in the last tick fed: the live hold reads it
    /// (task 0343), so a failure of our own scan or speed test is no evidence of an outage.
    pub fn own_activity(&self) -> bool {
        self.own
    }

    /// Feed one sample. Returns the instantaneous (windowed, not debounced) state
    /// and a transition if the debounced state changed. Call it on every tick of the path, in
    /// time order: the live loop and `--reclassify` both do, so they agree. The live loop gives a
    /// `now` with the boot clock, so a step of the wall clock does not change a duration (task 0827).
    ///
    /// The monitor's own activity in the tick and the lateness of the host ([`Late::host_late`]:
    /// overrun, or the tick right after a long tick, the one rule of the live hold and the
    /// analyzer; task 0357) are computed once here. The DNS memory, the loss window and the outage
    /// evidence all take them ([`discounted`]): a DNS query lost in such a tick does not count
    /// ([`DnsMemory::record`]).
    pub fn feed(&mut self, s: &Sample, isp_known: bool, now: impl Into<Moment>) -> (PathState, Option<Transition>) {
        let moment = now.into();
        let now = moment.at;
        let own = self.scan_tail.feed(s, now).any();
        let late = self.late.feed(s, self.cfg.tick_s).0.host_late();
        self.own = own;
        self.dns.record(s, discounted(own, late));
        self.gw_seen |= s.gw.as_ref().is_some_and(|g| g.ok);
        let base = instant_state(s, isp_known, self.dns.for_state(), self.gw_seen);
        // Live, the host's own heavy traffic is not known: the analyzer marks it (task 0358).
        self.window.push(s, WindowTick { state: base, own, late, heavy: false });
        let inst = if base == PathState::Ok && self.window.degraded(&self.cfg) { PathState::Degraded } else { base };
        self.linked |= has_link(carrier_of(s), inst);
        if !is_no_link_tick(s.role, inst, self.linked) {
            self.outage.end_if_stale(now, self.cfg.merge_gap_s);
            // A late tick is no evidence, as our own activity (tasks 0340, 0357).
            self.outage.add(EvidenceTick {
                at: now,
                state: inst,
                answered: router_answered(s),
                hop: HopTick::of(s, isp_known),
                discounted: discounted(own, late),
                router: RouterAddr::of(s.link.as_ref()),
            });
        }
        // Our own activity: the debounce does not move to a failure ([`Debounce::feed`]), the
        // sample still records the instantaneous state.
        let from = self.debounce.feed(inst, own);
        (inst, from.map(|from| self.transition(from, inst, moment)))
    }

    fn transition(&mut self, from: PathState, to: PathState, now: Moment) -> Transition {
        let prev_duration_s = now.since(self.since);
        self.since = now;
        Transition { from, to, prev_duration_s, at: now.at }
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
/// `carrier` is [`carrier_of`]: a tick that does not know it does not say that the path had link.
pub fn has_link(carrier: Option<bool>, s: PathState) -> bool {
    carrier.is_some_and(|c| c || !s.lacks_link())
}

/// A tick that the offline analyzer counts as no link (not measured, no outage): a wired path
/// without link or address, or a Wi-Fi path without them that had no link yet in this run
/// (`linked_in_run`). A Wi-Fi that never associated takes no part, as in the live loop
/// ([`takes_part_in_verdict`]); after it had link, losing it is a Wi-Fi failure.
pub fn is_no_link_tick(role: IfaceRole, s: PathState, linked_in_run: bool) -> bool {
    is_no_link(role, s) || (role == IfaceRole::Wifi && s.lacks_link() && !linked_in_run)
}

#[cfg(test)]
mod dns_class_tests;
#[cfg(test)]
mod tests;

//! Gateway evidence of one episode, and the layer verdict of one path alone (ADR 0010). Two or
//! more failing paths need the same evidence, with a lower minimum of ticks (ADR 0027,
//! `cross_path`).
//!
//! The state of a tick is no proof for a whole episode: `isp_down` and `wan_down` come also from
//! a gateway that never answers ICMP (`gw_seen` false) or from a run that starts inside an
//! outage, and the state that names an episode can hide nearer ticks (`dominant_state`). So the
//! episode counts its own evidence: the bad ticks in which the router answered in the same tick.
//! One counter ([`OutageEvidence`]) does it for the live classifier and the analyzer's episodes.

use super::limits;
use super::shared_answer::{RouterAddr, TickNote};
use crate::model::{PathState, Sample, Verdict};
use chrono::{DateTime, Utc};

/// The bad ticks of one episode, and how many of them show that the path reached the router.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GatewayEvidence {
    /// Bad ticks of the episode.
    pub bad_ticks: u32,
    /// Bad ticks in which the router answered ([`router_answered`]).
    pub answered: u32,
    /// Bad ticks without a router answer on this path, in which another failing path behind the same
    /// router had one ([`super::share_tick`]). Only the proof of several paths together reads it.
    pub filled: u32,
    /// Bad ticks in which the ISP hop answered on this path ([`HopTick::Answered`]). The state
    /// `wan_down` alone does not show it: a tick without a result of the hop has it too.
    pub hop_answered: u32,
    /// Bad ticks without a result of the known ISP hop on this path ([`HopTick::NoResult`]).
    pub hop_no_result: u32,
    /// The first and the last of these bad ticks; `None`: not known.
    pub span: Option<(DateTime<Utc>, DateTime<Utc>)>,
    /// The configured debounce in ticks (`Classify::debounce_ticks`): the proof needs at least
    /// this many bad ticks, and never fewer than [`limits::MIN_GATEWAY_EVIDENCE_TICKS`].
    pub min_ticks: u32,
    /// Offline only: discounted ticks (our own activity or a late host, [`super::discounted`])
    /// changed the state that names the episode, so the state is no proof of a layer (stage
    /// `episodes`, ADR 0010 rule 1).
    pub discounted_named_state: bool,
}

impl GatewayEvidence {
    /// No bad tick: proves nothing.
    pub const NONE: GatewayEvidence = GatewayEvidence {
        bad_ticks: 0,
        answered: 0,
        filled: 0,
        hop_answered: 0,
        hop_no_result: 0,
        span: None,
        min_ticks: 0,
        discounted_named_state: false,
    };

    /// Adds one counted bad tick.
    fn add(&mut self, t: &EvidenceTick) {
        self.bad_ticks += 1;
        self.answered += u32::from(t.answered);
        self.hop_answered += u32::from(t.hop == HopTick::Answered);
        self.hop_no_result += u32::from(t.hop == HopTick::NoResult);
        self.span = Some((self.span.map_or(t.at, |(first, _)| first), t.at));
    }

    /// A failure in `state` lies beyond the router, when the router answered
    /// ([`proves_beyond_router`]): `isp_down`, `wan_down`, `dns_down`.
    pub fn is_beyond_router_state(state: PathState) -> bool {
        matches!(state, PathState::IspDown | PathState::WanDown | PathState::DnsDown)
    }

    /// The router answered in at least [`limits::GATEWAY_EVIDENCE_SHARE`] of the bad ticks;
    /// there are at least [`limits::MIN_GATEWAY_EVIDENCE_TICKS`] of them and at least the
    /// debounce (task 0316); discounted ticks did not name the state.
    pub fn proves_router_reached(self) -> bool {
        self.proves_with(self.min_ticks.max(limits::MIN_GATEWAY_EVIDENCE_TICKS), self.answered)
    }

    /// The same proof when another path fails too: [`limits::MIN_COMPARED_EVIDENCE_TICKS`] counted
    /// ticks are enough (ADR 0027).
    pub fn proves_router_reached_beside_another(self) -> bool {
        self.proves_with(limits::MIN_COMPARED_EVIDENCE_TICKS, self.answered)
    }

    /// The same proof from the answers of all failing paths behind the router of this path: in each
    /// tick one answer on any of them is enough (ADR 0027, task 0816). It does not say that the
    /// router answered on this path.
    pub fn proves_router_reached_together(self) -> bool {
        self.proves_with(limits::MIN_COMPARED_EVIDENCE_TICKS, self.answered + self.filled)
    }

    /// The router answers of this path cover the outage `longest` of another path: they are at least
    /// [`limits::LONGEST_OUTAGE_COVER_SHARE`] of its bad ticks (ADR 0027, task 0819). Only the part of
    /// them that lies inside that outage counts.
    pub fn covers(self, longest: &GatewayEvidence) -> bool {
        let inside = f64::from(self.answered) * self.part_inside(longest);
        inside >= limits::LONGEST_OUTAGE_COVER_SHARE * f64::from(longest.bad_ticks)
    }

    /// The part (0 to 1) of the time of this outage that lies inside the outage `other`. 1 when a time
    /// is not known.
    fn part_inside(self, other: &GatewayEvidence) -> f64 {
        let Some(((a, b), (from, to))) = self.span.zip(other.span) else { return 1.0 };
        let ms = |d: chrono::TimeDelta| d.num_milliseconds().max(0) as f64;
        let outside = ms(from - a) + ms(b - to);
        if outside == 0.0 { 1.0 } else { (1.0 - outside / ms(b - a)).max(0.0) }
    }

    /// The ISP hop answered on this path in its bad ticks, and not only before its result was lost:
    /// a tick without a result has the state `wan_down` too, so the answers must be at least as many
    /// as these ticks (task 0819).
    pub fn hop_spoke(self) -> bool {
        self.hop_answered > 0 && self.hop_answered >= self.hop_no_result
    }

    fn proves_with(self, min_ticks: u32, answered: u32) -> bool {
        !self.discounted_named_state
            && self.bad_ticks >= min_ticks
            && f64::from(answered) >= limits::GATEWAY_EVIDENCE_SHARE * f64::from(self.bad_ticks)
    }
}

/// One tick with link of a path, as the outage evidence reads it.
#[derive(Debug, Clone, Copy)]
pub struct EvidenceTick {
    pub at: DateTime<Utc>,
    pub state: PathState,
    /// [`router_answered`] of the tick.
    pub answered: bool,
    /// What the ISP hop said in the tick.
    pub hop: HopTick,
    /// The tick is no evidence ([`super::discounted`]): our own speed test, scan or scan tail ran
    /// in it, or the host was late (task 0340).
    pub discounted: bool,
    /// The router of the path in this tick; `None`: not known.
    pub router: Option<RouterAddr>,
}

/// The evidence of the current outage of one path: the one counter of the live classifier
/// (`PathClassifier`) and of the analyzer's open episode (stage `episodes`), so they agree
/// (ADR 0010, task 0318).
///
/// An outage ends at the first tick with link more than the merge gap after its last bad tick
/// ([`OutageEvidence::end_if_stale`]). A tick without link ([`super::is_no_link_tick`]) is no
/// part of an outage: the caller feeds it to neither method, so it neither extends nor ends one.
/// A tick of our own activity extends the outage but is no evidence: our load can make the radio
/// fail. A late tick (`Sample::overrun`) is the same: its probes can have timed out on the host.
#[derive(Debug, Clone, Copy, Default)]
pub struct OutageEvidence {
    /// The first bad tick of the outage: the start of the analyzer's episode.
    start: Option<DateTime<Utc>>,
    /// The first bad tick of the outage that is evidence (not [`super::discounted`]) after its
    /// last discounted bad tick. Only the live open run reads it.
    first_counted: Option<DateTime<Utc>>,
    last_bad: Option<DateTime<Utc>>,
    gateway: GatewayEvidence,
    /// The last bad tick, when it is evidence: the other paths of the same tick read it.
    last_counted: Option<TickNote>,
}

impl OutageEvidence {
    /// No outage yet. Its proof needs at least `debounce_ticks` bad ticks
    /// ([`GatewayEvidence::min_ticks`]).
    pub fn new(debounce_ticks: u32) -> Self {
        Self {
            start: None,
            first_counted: None,
            last_bad: None,
            gateway: GatewayEvidence { min_ticks: debounce_ticks, ..GatewayEvidence::NONE },
            last_counted: None,
        }
    }

    /// The last bad tick is more than `gap_s` seconds before `at`: the outage is over.
    pub fn is_stale(&self, at: DateTime<Utc>, gap_s: i64) -> bool {
        self.last_bad.is_some_and(|t| is_past_gap(t, at, gap_s))
    }

    /// Ends the outage when a tick with link at `at` comes more than `gap_s` seconds after its
    /// last bad tick, as it closes an analyzer episode; a later clock step back then finds no old
    /// evidence (review 0316 R2-3). The next bad tick starts a new outage.
    pub fn end_if_stale(&mut self, at: DateTime<Utc>, gap_s: i64) {
        if self.is_stale(at, gap_s) {
            *self = Self::new(self.gateway.min_ticks);
        }
    }

    /// Feeds one tick with link of the path, in time order: a bad tick extends the outage, and
    /// counts as evidence when it is not our own activity. Call [`Self::end_if_stale`] first.
    pub fn add(&mut self, t: EvidenceTick) {
        if !super::is_bad(t.state) {
            return;
        }
        self.start.get_or_insert(t.at);
        self.last_bad = Some(t.at);
        self.last_counted = (!t.discounted).then(|| TickNote::new(t.at, t.state, t.answered, t.router));
        if t.discounted {
            // As the debounce forgets its candidate on our own bad tick: the ticks before our
            // activity do not start a network run after it (task 0402 r3).
            self.first_counted = None;
        } else {
            self.first_counted.get_or_insert(t.at);
            self.gateway.add(&t);
        }
    }

    /// The bad ticks of the outage that are not our own activity, and those with a router answer.
    pub fn gateway(&self) -> GatewayEvidence {
        self.gateway
    }

    /// The last bad tick, when it is evidence, for [`super::share_tick`].
    pub fn tick_note(&self) -> Option<TickNote> {
        self.last_counted
    }

    /// The last tick of another path: its router answer fills the silent tick of this path.
    pub(super) fn hear(&mut self, other: &TickNote) {
        if let Some(mine) = self.last_counted.as_mut().filter(|m| other.answers(m)) {
            mine.close();
            self.gateway.filled += 1;
        }
    }

    /// The time of the last bad tick of the outage.
    pub fn last_bad(&self) -> Option<DateTime<Utc>> {
        self.last_bad
    }

    /// The bad ticks of the outage: its first and its last; `None` before the first bad tick.
    pub fn run(&self) -> Option<OutageRun> {
        Some(OutageRun { start: self.start?, first_counted: self.first_counted, last_bad: self.last_bad? })
    }
}

/// `at` is more than `gap_s` seconds after the last bad tick `last_bad`: the one merge rule of an
/// outage and an analyzer episode.
fn is_past_gap(last_bad: DateTime<Utc>, at: DateTime<Utc>, gap_s: i64) -> bool {
    (at - last_bad).num_seconds() > gap_s
}

/// The run of bad ticks of one outage ([`OutageEvidence::run`]): it starts where the analyzer's
/// episode of the same ticks starts. The live open run reads it (task 0402).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutageRun {
    /// The first bad tick.
    pub start: DateTime<Utc>,
    /// The first bad tick that is evidence (not our own activity, not a late host:
    /// [`super::discounted`]) after the last discounted bad tick. `None` while the last bad tick
    /// was discounted. Only the live open run reads it; the report episode starts at `start`.
    pub first_counted: Option<DateTime<Utc>>,
    /// The last bad tick.
    pub last_bad: DateTime<Utc>,
}

impl OutageRun {
    /// The run is over at `at`: more than `gap_s` seconds after its last bad tick
    /// ([`OutageEvidence::is_stale`]). The classifier ends it only at the next tick with link, so
    /// a path without link (a wired path without carrier) keeps a run that is over.
    pub fn is_stale(&self, at: DateTime<Utc>, gap_s: i64) -> bool {
        is_past_gap(self.last_bad, at, gap_s)
    }
}

/// The router answered through this path in this tick: the gateway answered ICMP, or the ISP hop
/// or an internet target answered by address (that traffic went through the router, ADR 0027).
/// Discovery never takes the gateway as the ISP hop; a hop set in the config to the gateway
/// address is the router itself, so its answer is a router answer too.
pub fn router_answered(s: &Sample) -> bool {
    s.gw.as_ref().is_some_and(|r| r.ok) || hop_answered(s) || s.net.ok > 0 || s.tcp.as_ref().is_some_and(|t| t.ok > 0)
}

/// The ISP hop answered through this path in this tick. No result is no answer.
fn hop_answered(s: &Sample) -> bool {
    s.isp.as_ref().is_some_and(|r| r.ok)
}

/// What the ISP hop said through a path in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HopTick {
    Answered,
    /// No answer; or the hop was not known yet, so no answer was possible.
    Silent,
    /// The hop was known, but the tick has no result: its probe failed on the host.
    NoResult,
}

impl HopTick {
    /// `isp_known`: the hop answered in this run before the end of this tick.
    pub fn of(s: &Sample, isp_known: bool) -> Self {
        if hop_answered(s) {
            HopTick::Answered
        } else if s.isp.is_none() && isp_known {
            HopTick::NoResult
        } else {
            HopTick::Silent
        }
    }
}

/// The episode proves that it failed beyond the radio and the router's LAN side: its state is
/// beyond the router (`isp_down`, `wan_down`, `dns_down`) and its evidence shows the router
/// answered in its bad ticks. A weak or busy radio cannot explain such an episode.
pub fn proves_beyond_router(state: PathState, ev: GatewayEvidence) -> bool {
    GatewayEvidence::is_beyond_router_state(state) && ev.proves_router_reached()
}

/// The layer verdict of one failing path with no other path to compare. The layer is named only
/// when [`proves_beyond_router`] holds: `dns_down` gives `Dns` (the radio carried traffic,
/// `Verdict::proves_radio_carried_traffic`), `isp_down` and `wan_down` the
/// layer beyond the router as for two paths (ADR 0009); only a real answer of the ISP hop gives the
/// internet ([`GatewayEvidence::hop_spoke`]). Everything else fails closed to
/// `SinglePath`, so one path never blames the network without proof. The router itself is not
/// excluded; every surface says so for a one-path verdict.
pub fn one_path_verdict(state: PathState, ev: GatewayEvidence, isp_known: bool) -> Verdict {
    if !proves_beyond_router(state, ev) {
        Verdict::SinglePath
    } else if state == PathState::DnsDown {
        Verdict::Dns
    } else {
        super::beyond_router(state == PathState::IspDown, isp_known && ev.hop_spoke())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LinkState, MultiResult, ProbeResult};

    fn ev(bad_ticks: u32, answered: u32) -> GatewayEvidence {
        GatewayEvidence { bad_ticks, answered, hop_answered: answered, ..GatewayEvidence::NONE }
    }

    /// Task 0300 rows: the state alone proves nothing; the share of ticks with a router answer
    /// does. (state, bad ticks, answered, hop known, verdict)
    #[test]
    fn one_path_names_a_layer_only_with_a_router_answer_in_its_bad_ticks() {
        use PathState::*;
        use Verdict::{Dns, InternetProblem, LineProblem, SinglePath, UpstreamProblem};
        let rows = [
            // Clean episode: the router answered in every bad tick.
            (IspDown, 600, 600, true, LineProblem),
            (WanDown, 300, 300, true, InternetProblem),
            (WanDown, 300, 300, false, UpstreamProblem),
            (DnsDown, 120, 120, true, Dns),
            // A few lost gateway replies in a long outage still prove it.
            (IspDown, 600, 580, true, LineProblem),
            // The gateway never answers ICMP: no proof.
            (IspDown, 600, 0, true, SinglePath),
            (WanDown, 300, 0, false, SinglePath),
            // Mixed episode: 80 % of the bad ticks reached the router, 20 % did not.
            (WanDown, 120, 96, true, SinglePath),
            (DnsDown, 120, 96, true, SinglePath),
            // The run starts inside the outage: the first ticks have no answer.
            (IspDown, 100, 70, true, SinglePath),
            // Radio or router, no address, no link: a second path is needed.
            (LanDown, 300, 300, true, SinglePath),
            (NoIp, 300, 300, true, SinglePath),
            (LinkDown, 300, 300, true, SinglePath),
            (Degraded, 300, 300, true, SinglePath),
            // No bad tick counted: no proof.
            (IspDown, 0, 0, true, SinglePath),
            // Too few bad ticks that are not our own activity (task 0316): no proof.
            (WanDown, 1, 1, true, SinglePath),
            (WanDown, 2, 2, true, SinglePath),
            (WanDown, 3, 3, true, InternetProblem),
        ];
        for (state, bad, answered, known, want) in rows {
            assert_eq!(one_path_verdict(state, ev(bad, answered), known), want, "{state:?} {answered}/{bad} hop known {known}");
        }
        // A longer debounce raises the minimum (review 0316, F2); our own ticks that named the
        // state take the proof away (F1).
        let slow = |bad, answered| GatewayEvidence { min_ticks: 6, ..ev(bad, answered) };
        assert_eq!(one_path_verdict(WanDown, slow(5, 5), true), SinglePath);
        assert_eq!(one_path_verdict(WanDown, slow(6, 6), true), InternetProblem);
        let named_by_own = GatewayEvidence { discounted_named_state: true, ..ev(300, 300) };
        assert_eq!(one_path_verdict(IspDown, named_by_own, true), SinglePath);
    }

    #[test]
    fn the_router_answered_when_the_gateway_or_the_internet_answered() {
        let link = LinkState { present: true, up: true, carrier: true, ..LinkState::default() };
        let base = Sample {
            v6: Default::default(),
            iface: "wlo1".into(),
            role: crate::model::IfaceRole::Wifi,
            link: Some(link),
            gw: Some(ProbeResult::fail("timeout")),
            isp: None,
            net: MultiResult { ok: 0, of: 3, rtt_ms: None, host_ms: None },
            tcp: None,
            dns: None,
            rx_delta: Some(0),
            tx_delta: Some(0),
            state: PathState::WanDown,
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
        };
        assert!(!router_answered(&base), "a silent gateway and no internet: no answer");
        assert!(router_answered(&Sample { gw: Some(ProbeResult::ok(4.0)), ..base.clone() }));
        assert!(router_answered(&Sample { net: MultiResult { ok: 1, of: 3, rtt_ms: Some(15.0), host_ms: None }, ..base.clone() }));
        assert!(router_answered(&Sample {
            gw: None,
            tcp: Some(MultiResult { ok: 1, of: 1, rtt_ms: Some(20.0), host_ms: None }),
            ..base.clone()
        }));
        // The ISP hop is beyond the router: its answer shows that the router forwards (task 0770).
        assert!(router_answered(&Sample { isp: Some(ProbeResult::ok(9.0)), ..base.clone() }));
        assert!(!router_answered(&Sample { isp: Some(ProbeResult::fail("timeout")), ..base.clone() }));
        assert!(!router_answered(&Sample { gw: None, ..base }), "no gateway probe");
    }

    /// The run starts at the first bad tick, our own ticks too, as the analyzer's episode does;
    /// a tick with link after the merge gap ends it (task 0402).
    #[test]
    fn the_outage_run_starts_at_the_first_bad_tick_and_ends_after_the_merge_gap() {
        let t = |s: i64| DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap();
        let tick = |s, state, discounted| EvidenceTick { at: t(s), state, answered: false, hop: HopTick::Silent, discounted, router: None };
        let mut e = OutageEvidence::new(3);
        let mut feed = |s, state, discounted| {
            e.end_if_stale(t(s), 5);
            e.add(tick(s, state, discounted));
            e.run()
        };
        assert_eq!(feed(9, PathState::Ok, false), None, "no bad tick: no run");
        let run = |a, c: Option<i64>, b| Some(OutageRun { start: t(a), first_counted: c.map(t), last_bad: t(b) });
        assert_eq!(feed(10, PathState::WanDown, true), run(10, None, 10), "our own tick starts the run, but counts not");
        assert_eq!(feed(11, PathState::LanDown, false), run(10, Some(11), 11), "another bad state: the same run");
        assert_eq!(feed(12, PathState::LanDown, true), run(10, None, 12), "our own tick again: the counted start is gone");
        assert_eq!(feed(13, PathState::LanDown, false), run(10, Some(13), 13), "the first counted tick after it");
        assert_eq!(feed(14, PathState::Ok, true), run(10, Some(13), 13), "our own good tick changes nothing");
        assert_eq!(feed(16, PathState::Ok, false), run(10, Some(13), 13), "a good tick inside the gap keeps it");
        assert!(!run(10, Some(13), 13).unwrap().is_stale(t(18), 5) && run(10, Some(13), 13).unwrap().is_stale(t(19), 5));
        assert_eq!(feed(19, PathState::Ok, false), None, "after the gap: over");
        assert_eq!(feed(20, PathState::WanDown, false), run(20, Some(20), 20), "the next bad tick starts a new run");
    }

    #[test]
    fn evidence_counts_bad_ticks_and_answers() {
        let mut e = GatewayEvidence::NONE;
        assert!(!e.proves_router_reached());
        let at = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        for (answered, hop) in [(true, HopTick::Answered), (true, HopTick::Answered), (false, HopTick::NoResult)] {
            e.add(&EvidenceTick { at, state: PathState::WanDown, answered, hop, discounted: false, router: None });
        }
        assert_eq!(e, GatewayEvidence { hop_no_result: 1, span: Some((at, at)), ..ev(3, 2) });
        assert!(!e.proves_router_reached());
    }
}

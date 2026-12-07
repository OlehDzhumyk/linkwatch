//! Stage `episodes`: bad ticks become episodes.
//!
//! The streaming half ([`OpenEp`]) collects the bad ticks of one interface while samples arrive.
//! The finishing half ([`finalize`]) closes the episodes that are still open, backfills the
//! Wi-Fi band from the Wi-Fi stream and sorts the list by [`ClosedEp::time_order`].
//!
//! The output is [`ClosedEp`]: an episode without a cause and without a finding. Stage
//! `cross_path` reads it and stage `attribute` (`facts.rs`) makes the public [`Episode`] from it,
//! so no episode exists with an empty cause or a placeholder finding.

use super::super::engine::IfAcc;
use super::super::*;
use super::windows::BAND_BACKFILL_S;
use crate::classify::{EvidenceTick, GatewayEvidence, OutageEvidence};
use attribution::OwnTicks;

/// An attributed episode with the per-episode counters that the later stages need.
pub(in crate::analyze) type Tracked = (Episode, EpFlags);

/// A closed episode as this stage leaves it: when, where and in which state, with its counters.
/// It has no cause (stage `cross_path`) and no finding (stage `attribute`) yet.
#[derive(Clone)]
pub(in crate::analyze) struct ClosedEp {
    pub iface: String,
    pub role: IfaceRole,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub duration_s: f64,
    pub ticks: u32,
    /// The state that names the episode ([`dominant_state`]).
    pub state: PathState,
    /// The first bad state that is not noise ([`onset_state`]).
    pub onset_state: PathState,
    pub band: Option<String>,
    /// Notes about the monitor's own activity during the episode.
    pub context: Vec<Msg>,
    pub flags: EpFlags,
}

impl ClosedEp {
    /// The same order as [`Episode::time_order`]: by start, then interface name, then end.
    pub(in crate::analyze) fn time_order(&self, other: &ClosedEp) -> std::cmp::Ordering {
        time_key(self.start, &self.iface, self.end).cmp(&time_key(other.start, &other.iface, other.end))
    }
}

/// The open episode of one interface: counters of its bad ticks so far.
#[derive(Default, Clone)]
pub(in crate::analyze) struct OpenEp {
    start: Option<DateTime<Utc>>,
    ticks: u32,
    /// Bad ticks per state, in the order the states first appeared.
    states: Vec<(PathState, u32)>,
    /// Bad ticks per state in which the ISP hop was known.
    hop_known: Vec<(PathState, u32)>,
    /// Bad ticks per state that are not our own activity and not late (`BadTick::sample_overrun`).
    states_not_own: Vec<(PathState, u32)>,
    /// The last bad tick and the gateway evidence: the one counter of the live classifier
    /// (`classify::OutageEvidence`, ADR 0010).
    evidence: OutageEvidence,
    bands: BTreeMap<String, u32>,
    hour_ticks: [u32; 24],
    /// Bad ticks with our own activity or the host's own load (dose for the attribution).
    own: OwnTicks,
    /// The start of the outage of the path: the first bad tick after a good tick with link.
    /// A hole without ticks (a restart, a stop, a host freeze) closes an episode but does not
    /// end the outage, so it stays over the episodes that follow (task 0336). It survives
    /// [`OpenEp::close`].
    outage_start: Option<DateTime<Utc>>,
    /// A tick with link that was not bad came after the last bad tick.
    good_after_bad: bool,
}

/// What the stage needs to know about one bad tick.
pub(in crate::analyze) struct BadTick {
    pub state: PathState,
    /// The ISP hop was known at this tick in its run (`analyze::hop::HopKnown::at`).
    pub isp_known: bool,
    pub hour: usize,
    /// The router answered through the path in this tick (`classify::router_answered`).
    pub router_answered: bool,
    /// Wi-Fi band of the tick, when known.
    pub band: Option<String>,
    pub overrun: bool,
    /// The wall time of the tick when `overrun` (`attribution::OwnTicks::late_tick_s`), else 0.
    pub late_s: f64,
    /// The tick's own `overrun` flag (`Sample::overrun`), without the tick after a long tick: the
    /// live classifier reads only this one, so the gateway evidence agrees (task 0340).
    pub sample_overrun: bool,
    /// The monitor's own speed test, scan and scan tail in this tick.
    pub own: crate::classify::OwnActivity,
    pub self_traffic: bool,
    /// The configured debounce in ticks: the gateway evidence needs at least this many
    /// (`classify::GatewayEvidence::min_ticks`).
    pub debounce_ticks: u32,
}

/// Counters of a closed episode that are not part of the public [`Episode`].
#[derive(Clone, Default)]
pub(in crate::analyze) struct EpFlags {
    /// The ISP hop was known in at least half of the ticks that have the episode state: the
    /// layer verdict of the episode takes it (stage `cross_path`).
    pub isp_known: bool,
    /// The bad ticks and those with a router answer: the proof of a one-path layer verdict
    /// (`classify::one_path_verdict`, stage `cross_path`) and of an outage beyond the radio
    /// (stage `attribute`).
    pub gateway: GatewayEvidence,
    pub own: OwnTicks,
    pub bands: BTreeMap<String, u32>,
    pub hour_ticks: [u32; 24],
}

impl OpenEp {
    /// The last bad tick is more than `gap_s` seconds before `ts`: the episode is over.
    pub(in crate::analyze) fn is_stale(&self, ts: DateTime<Utc>, gap_s: i64) -> bool {
        self.evidence.is_stale(ts, gap_s)
    }

    /// Adds a bad tick at `ts` with link. Close a stale episode first ([`OpenEp::is_stale`]).
    ///
    /// An `isp_down` taken while the hop was not known counts as `wan_down`
    /// (`classify::without_unseen_hop`), tick by tick as the live loop decides (ADR 0009). Only
    /// a recording of a version before that rule has one: the live loop and `--reclassify` do
    /// not record it, and a load that leaves out old lines first seeds the hop state with them
    /// (`session::load`), so for them this changes nothing.
    pub(in crate::analyze) fn add_bad_tick(&mut self, ts: DateTime<Utc>, t: BadTick) {
        if self.start.is_none() {
            self.evidence = OutageEvidence::new(t.debounce_ticks);
            if self.good_after_bad || self.outage_start.is_none() {
                self.outage_start = Some(ts);
            }
        }
        self.good_after_bad = false;
        self.start.get_or_insert(ts);
        self.ticks += 1;
        self.own.add(t.own, t.self_traffic, t.overrun, t.late_s);
        // The tick has link (ingest skips the others); our own activity and a late tick are no
        // evidence. The caller closed a stale episode already, so no gap ends the outage here.
        self.evidence.add(EvidenceTick { at: ts, state: t.state, answered: t.router_answered, own: t.own.any() || t.sample_overrun });
        self.hour_ticks[t.hour] += 1;
        if let Some(band) = t.band {
            *self.bands.entry(band).or_default() += 1;
        }
        let state = crate::classify::without_unseen_hop(t.state, t.isp_known);
        count(&mut self.states, state);
        if !t.own.any() && !t.sample_overrun {
            count(&mut self.states_not_own, state);
        }
        if t.isp_known {
            count(&mut self.hop_known, state);
        }
    }

    /// A tick with link that is not bad: a later bad tick starts a new outage.
    pub(in crate::analyze) fn add_good_tick(&mut self) {
        self.good_after_bad = true;
    }

    /// The start of the outage of the path when its episode is still open at `at`: the episode
    /// has a bad tick at most `gap_s` seconds before `at` ([`OpenEp::is_stale`]).
    pub(in crate::analyze) fn open_outage_start(&self, at: DateTime<Utc>, gap_s: i64) -> Option<DateTime<Utc>> {
        self.start.and(self.outage_start).filter(|_| !self.is_stale(at, gap_s))
    }

    /// Close the episode (if any) and reset the accumulator; the outage start stays.
    pub(in crate::analyze) fn close(&mut self, iface: &str, role: Option<IfaceRole>, tick: Duration, tick_s: f64) -> Option<ClosedEp> {
        let (Some(st), Some(lb)) = (self.start, self.evidence.last_bad()) else { return None };
        let open = std::mem::take(self);
        (self.outage_start, self.good_after_bad) = (open.outage_start, open.good_after_bad);
        let end_base = lb.max(st);
        let state = dominant_state(&open.states);
        let onset_state = onset_state(&open.states);
        let dom_band = open.bands.iter().max_by_key(|(_, c)| **c).map(|(k, _)| k.clone());
        let context = open_context(&open);
        let flags = EpFlags {
            isp_known: 2 * ticks_of(&open.hop_known, state) >= ticks_of(&open.states, state),
            // Our own ticks named the state: it proves no layer (ADR 0010 rule 1).
            gateway: GatewayEvidence { own_named_state: dominant_state(&open.states_not_own) != state, ..open.evidence.gateway() },
            own: open.own,
            bands: open.bands,
            hour_ticks: open.hour_ticks,
        };
        Some(ClosedEp {
            iface: iface.to_string(),
            role: role.unwrap_or(IfaceRole::Other),
            start: st,
            end: end_base + tick,
            duration_s: (end_base - st).num_milliseconds().max(0) as f64 / 1000.0 + tick_s,
            ticks: open.ticks,
            state,
            onset_state,
            band: dom_band,
            context,
            flags,
        })
    }
}

/// Adds one tick of `state` to `states`.
fn count(states: &mut Vec<(PathState, u32)>, state: PathState) {
    match states.iter_mut().find(|(st, _)| *st == state) {
        Some((_, c)) => *c += 1,
        None => states.push((state, 1)),
    }
}

/// The ticks of `state` in `states`.
fn ticks_of(states: &[(PathState, u32)], state: PathState) -> u32 {
    states.iter().find(|(st, _)| *st == state).map_or(0, |(_, c)| *c)
}

/// Notes that the monitor's own activity during the episode needs.
fn open_context(o: &OpenEp) -> Vec<Msg> {
    let mut v = vec![];
    if o.own.scan + o.own.scan_tail > 0 {
        v.push(crate::msg!("c_own_scan", "monitor's own Wi-Fi scan was running (off-channel)"));
    }
    if o.own.speedtest > 0 {
        v.push(crate::msg!("c_own_speed", "monitor's own speed test was running"));
    }
    v
}

/// The start of the outage that is open at `to`: the earliest outage start
/// ([`OpenEp::open_outage_start`]) of the paths whose episode is still open. None when no
/// episode is open or the data is empty.
pub(in crate::analyze) fn open_outage_start(ifs: &BTreeMap<String, IfAcc>, to: Option<DateTime<Utc>>, gap_s: i64) -> Option<DateTime<Utc>> {
    let to = to?;
    ifs.values().filter_map(|a| a.open.open_outage_start(to, gap_s)).min()
}

/// Close the episodes that are still open at the end of the data, backfill the Wi-Fi band of
/// episodes whose samples carried no frequency, and sort by [`ClosedEp::time_order`].
///
/// The open episodes are closed on a copy: the interfaces keep them, because more samples may
/// still extend them (live report).
pub(in crate::analyze) fn finalize(
    mut episodes: Vec<ClosedEp>,
    ifs: &BTreeMap<String, IfAcc>,
    tick: Duration,
    tick_s: f64,
) -> Vec<ClosedEp> {
    for (name, a) in ifs {
        if let Some(ep) = a.open.clone().close(name, a.link.role, tick, tick_s) {
            episodes.push(ep);
        }
    }
    backfill_bands(&mut episodes, ifs);
    episodes.sort_by(|a, b| a.time_order(b));
    episodes
}

/// Backfill Wi-Fi episode band from the Wi-Fi stream if samples lacked `freq_mhz`.
fn backfill_bands(episodes: &mut [ClosedEp], ifs: &BTreeMap<String, IfAcc>) {
    for ep in episodes.iter_mut() {
        if ep.role == IfaceRole::Wifi
            && ep.band.is_none()
            && let Some(a) = ifs.get(&ep.iface)
            && !a.radio.wifi_freqs.is_empty()
        {
            let mid = ep.start + Duration::milliseconds((ep.end - ep.start).num_milliseconds() / 2);
            let best = a
                .radio
                .wifi_freqs
                .iter()
                .map(|(t, f)| ((*t - mid).num_seconds().abs(), *f))
                .filter(|(dt, _)| *dt <= BAND_BACKFILL_S)
                .min_by_key(|(dt, _)| *dt);
            if let Some((_, f)) = best {
                // Do not add backfilled ticks to flags.bands: the sample stage never added them to a.radio.bands[b].
                ep.band = Some(wifi_band(f).to_string());
            }
        }
    }
}

/// Share of an episode's bad ticks that a nearer failure needs to name the episode.
/// Engineering estimate: a router reboot shows the dead gateway first and then a long WAN
/// reconnect; the gateway part is the cause. A one-tick blip of a nearer state is not.
const NEAR_STATE_SHARE: f64 = 0.25;

/// The state that names an episode: the failure nearest to the user among the states with at
/// least [`NEAR_STATE_SHARE`] of the bad ticks (the most frequent state always qualifies).
/// A dead gateway also hides the line and the internet, so the nearer failure explains the rest.
pub(super) fn dominant_state(states: &[(PathState, u32)]) -> PathState {
    states
        .iter()
        .filter(|(_, c)| qualifies(states, *c))
        .min_by_key(|(st, _)| nearness_rank(*st))
        .map(|(st, _)| *st)
        .unwrap_or(PathState::Unknown)
}

/// The first state of the episode that is not noise: the first state (in the order of first
/// appearance) that passes the same share rule as [`dominant_state`]. A one-tick blip before
/// the real failure is not the onset. The most frequent state always qualifies, so an episode
/// that has any state has an onset.
pub(super) fn onset_state(states: &[(PathState, u32)]) -> PathState {
    states.iter().find(|(_, c)| qualifies(states, *c)).map_or(PathState::Unknown, |(st, _)| *st)
}

/// A state with `count` bad ticks names or starts the episode: it is the most frequent state or
/// has at least [`NEAR_STATE_SHARE`] of all bad ticks.
fn qualifies(states: &[(PathState, u32)], count: u32) -> bool {
    let total: u32 = states.iter().map(|(_, c)| c).sum();
    let max = states.iter().map(|(_, c)| *c).max().unwrap_or(0);
    count == max || f64::from(count) >= NEAR_STATE_SHARE * f64::from(total)
}

/// How close to the measuring device a failure is (lower = nearer).
fn nearness_rank(s: PathState) -> u8 {
    match s {
        PathState::LinkDown => 0,
        PathState::NoIp => 1,
        PathState::LanDown => 2,
        PathState::IspDown => 3,
        PathState::WanDown => 4,
        PathState::DnsDown => 5,
        _ => 9,
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::t0;
    use super::*;

    fn tick(state: PathState) -> BadTick {
        BadTick {
            state,
            isp_known: true,
            hour: 3,
            router_answered: true,
            band: None,
            overrun: false,
            late_s: 0.0,
            sample_overrun: false,
            own: Default::default(),
            self_traffic: false,
            debounce_ticks: 0,
        }
    }

    /// An episode keeps how many of its bad ticks had a router answer (task 0300): 80 `wan_down`
    /// ticks with the gateway answering and 20 `lan_down` ticks without proves no layer.
    #[test]
    fn a_closed_episode_counts_its_ticks_with_a_router_answer() {
        const { assert!(crate::classify::limits::GATEWAY_EVIDENCE_SHARE > 1.0 - NEAR_STATE_SHARE) };
        let mut o = OpenEp::default();
        for s in 0..100 {
            let lan = s < 20;
            let state = if lan { PathState::LanDown } else { PathState::WanDown };
            o.add_bad_tick(at(s), BadTick { router_answered: !lan, ..tick(state) });
        }
        let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
        assert_eq!(ep.state, PathState::WanDown, "20 % lan_down is below the near-state share");
        assert_eq!(ep.flags.gateway, GatewayEvidence { bad_ticks: 100, answered: 80, ..GatewayEvidence::NONE });
        assert!(!ep.flags.gateway.proves_router_reached());
    }

    fn at(s: i64) -> DateTime<Utc> {
        t0() + Duration::seconds(s)
    }

    #[test]
    fn most_frequent_state_names_the_episode() {
        // 9 WAN ticks and 1 LAN tick: the LAN share (10 %) is below the near-state share.
        assert_eq!(dominant_state(&[(PathState::WanDown, 9), (PathState::LanDown, 1)]), PathState::WanDown);
    }

    #[test]
    fn nearer_state_with_a_quarter_share_names_the_episode() {
        assert_eq!(dominant_state(&[(PathState::WanDown, 3), (PathState::LanDown, 1)]), PathState::LanDown);
        assert_eq!(
            dominant_state(&[(PathState::DnsDown, 5), (PathState::IspDown, 5)]),
            PathState::IspDown,
            "tie goes to the nearer failure"
        );
        assert_eq!(dominant_state(&[]), PathState::Unknown);
    }

    #[test]
    fn onset_state_is_the_first_bad_state_not_the_dominant_one() {
        let mut o = OpenEp::default();
        // The path starts as WAN down, then the router stops answering for most of the episode.
        for (s, st) in
            [(0, PathState::WanDown), (1, PathState::LanDown), (2, PathState::LanDown), (3, PathState::LanDown), (4, PathState::WanDown)]
        {
            o.add_bad_tick(at(s), tick(st));
        }
        let ep = o.close("eth0", Some(IfaceRole::Ethernet), Duration::seconds(1), 1.0).expect("episode");
        assert_eq!((ep.onset_state, ep.state), (PathState::WanDown, PathState::LanDown));
        // An episode that never changes starts as it ends.
        let mut o = OpenEp::default();
        o.add_bad_tick(at(0), tick(PathState::IspDown));
        o.add_bad_tick(at(1), tick(PathState::IspDown));
        let ep = o.close("eth0", None, Duration::seconds(1), 1.0).expect("episode");
        assert_eq!((ep.onset_state, ep.state), (PathState::IspDown, PathState::IspDown));
    }

    #[test]
    fn onset_skips_a_one_tick_blip_of_another_state() {
        // 1 LanDown tick, then 80 WanDown ticks: the blip is noise for the onset as well.
        let states = [(PathState::LanDown, 1), (PathState::WanDown, 80)];
        assert_eq!((onset_state(&states), dominant_state(&states)), (PathState::WanDown, PathState::WanDown));
        // 40 LanDown ticks, then 41 WanDown ticks: the first state is a real part of the episode.
        let states = [(PathState::LanDown, 40), (PathState::WanDown, 41)];
        assert_eq!((onset_state(&states), dominant_state(&states)), (PathState::LanDown, PathState::LanDown));
        // A quarter of the ticks is enough to start the episode; a tenth is not.
        assert_eq!(onset_state(&[(PathState::WanDown, 3), (PathState::DnsDown, 9)]), PathState::WanDown);
        assert_eq!(onset_state(&[(PathState::WanDown, 1), (PathState::DnsDown, 9)]), PathState::DnsDown);
        assert_eq!(onset_state(&[]), PathState::Unknown);
    }

    #[test]
    fn closed_episode_names_the_onset_by_the_share_rule() {
        let mut o = OpenEp::default();
        o.add_bad_tick(at(0), tick(PathState::LanDown));
        for s in 1..=80 {
            o.add_bad_tick(at(s), tick(PathState::WanDown));
        }
        let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
        assert_eq!((ep.onset_state, ep.state), (PathState::WanDown, PathState::WanDown));
    }

    #[test]
    fn an_isp_down_tick_counts_as_wan_down_while_the_hop_is_not_known() {
        // An old recording says `isp_down` for 300 ticks; the hop was known from tick `known`.
        // Per tick, as the live loop: (dominant state, the hop was known in its ticks).
        for (known, want) in [(50, (PathState::IspDown, true)), (250, (PathState::WanDown, false)), (0, (PathState::IspDown, true))] {
            let mut o = OpenEp::default();
            for s in 0..300 {
                o.add_bad_tick(at(s), BadTick { isp_known: s >= known, ..tick(PathState::IspDown) });
            }
            let ep = o.close("eth0", None, Duration::seconds(1), 1.0).expect("episode");
            assert_eq!((ep.state, ep.flags.isp_known), want, "known from tick {known}");
        }
    }

    #[test]
    fn closed_episode_ends_one_tick_after_the_last_bad_tick() {
        let mut o = OpenEp::default();
        for s in [10, 11, 12] {
            o.add_bad_tick(at(s), tick(PathState::LanDown));
        }
        assert!(!o.is_stale(at(15), 5), "3 s after the last bad tick is inside the gap");
        assert!(o.is_stale(at(18), 5));
        let ep = o.close("eth0", Some(IfaceRole::Ethernet), Duration::seconds(1), 1.0).expect("episode");
        assert_eq!((ep.start, ep.end), (at(10), at(13)));
        assert!((ep.duration_s - 3.0).abs() < 1e-9);
        assert_eq!((ep.ticks, ep.state, ep.role), (3, PathState::LanDown, IfaceRole::Ethernet));
        assert_eq!(ep.flags.hour_ticks[3], 3);
        // The accumulator is empty again.
        assert!(o.close("eth0", None, Duration::seconds(1), 1.0).is_none());
        assert!(!o.is_stale(at(1000), 5));
    }

    #[test]
    fn own_scan_and_speed_test_are_noted_in_the_episode() {
        let mut o = OpenEp::default();
        o.add_bad_tick(
            at(0),
            BadTick {
                own: crate::classify::OwnActivity { scan: true, speedtest: true, scan_tail: false },
                band: Some("5 GHz".into()),
                ..tick(PathState::WanDown)
            },
        );
        let ep = o.close("wlo1", Some(IfaceRole::Wifi), Duration::seconds(1), 1.0).expect("episode");
        let codes: Vec<&str> = ep.context.iter().map(|m| m.code.as_str()).collect();
        assert_eq!(codes, ["c_own_scan", "c_own_speed"]);
        assert_eq!(ep.flags.own, OwnTicks { scan: 1, speedtest: 1, ..Default::default() });
        assert_eq!(ep.band.as_deref(), Some("5 GHz"));
    }

    #[test]
    fn open_episodes_are_closed_and_the_band_is_backfilled_from_the_wifi_stream() {
        let mut ifs: BTreeMap<String, IfAcc> = BTreeMap::new();
        let w = ifs.entry("wlo1".into()).or_default();
        w.link.role = Some(IfaceRole::Wifi);
        w.open.add_bad_tick(at(100), tick(PathState::WanDown));
        w.radio.wifi_freqs.push((at(90), 5180));
        w.radio.wifi_freqs.push((at(400), 2412)); // too far from the episode
        let e = ifs.entry("eth0".into()).or_default();
        e.link.role = Some(IfaceRole::Ethernet);
        e.open.add_bad_tick(at(50), tick(PathState::LanDown));
        // Two closed episodes start in the same second; the Wi-Fi one was closed first.
        use super::super::fixtures::closed;
        let done = vec![
            closed("wlo1", IfaceRole::Wifi, 10, 2, PathState::WanDown),
            closed("eth0", IfaceRole::Ethernet, 10, 2, PathState::LanDown),
        ];
        let out = finalize(done, &ifs, Duration::seconds(1), 1.0);
        let order: Vec<(&str, i64)> = out.iter().map(|e| (e.iface.as_str(), (e.start - t0()).num_seconds())).collect();
        assert_eq!(order, [("eth0", 10), ("wlo1", 10), ("eth0", 50), ("wlo1", 100)], "sorted by start, then interface");
        assert_eq!(out[3].band.as_deref(), Some("5 GHz"));
        assert_eq!(out[2].band, None, "wired episodes get no band");
        assert!(
            ifs.get_mut("wlo1").expect("iface").open.close("wlo1", None, Duration::seconds(1), 1.0).is_some(),
            "the open episode stays open"
        );
    }
}

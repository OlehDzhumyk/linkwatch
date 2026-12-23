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
use super::super::limits::ISP_KNOWN_ONE_IN;
use super::super::*;
use super::dns_tally::{self, DnsLead, DnsQuery};
use super::windows::BAND_BACKFILL_S;
use crate::classify::{EvidenceTick, GatewayEvidence, OutageEvidence, RouterAddr, discounted};
use attribution::{DnsFacts, OwnTicks};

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
    /// Bad ticks per state that are not discounted (`classify::discounted`).
    states_not_discounted: Vec<(PathState, u32)>,
    /// The last bad tick and the gateway evidence: the one counter of the live classifier
    /// (`classify::OutageEvidence`, ADR 0010).
    evidence: OutageEvidence,
    bands: BTreeMap<String, u32>,
    hour_ticks: [u32; 24],
    /// Bad ticks with our own activity or the host's own load (dose for the attribution).
    own: OwnTicks,
    /// The DNS queries of the bad ticks by server class, and the ticks with a TCP answer (task 0224).
    dns: DnsFacts,
    /// The failed DNS queries of good ticks per class since that class answered: the start of the
    /// streak that makes `dns_down` (review r1 f2). It survives [`OpenEp::close`].
    dns_lead: DnsLead,
    /// The start of the outage of the path: the first bad tick after a good tick with link.
    /// A hole without ticks (a restart, a stop, a host freeze) closes an episode but does not
    /// end the outage, so it stays over the episodes that follow (task 0336). It survives
    /// [`OpenEp::close`].
    outage_start: Option<DateTime<Utc>>,
    /// A good tick came after the last bad tick.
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
    /// The ISP hop answered in this tick (`classify::hop_answered`).
    pub hop_answered: bool,
    /// The router of the path in this tick (`classify::share_tick`).
    pub router: Option<RouterAddr>,
    /// Wi-Fi band of the tick, when known.
    pub band: Option<String>,
    /// The host was late (own `overrun`, or the tick after a long tick): the tick's wall time.
    pub late_s: Option<f64>,
    /// The monitor's own speed test, scan and scan tail in this tick.
    pub own: crate::classify::OwnActivity,
    pub self_traffic: bool,
    /// The classed DNS query of the tick (task 0224).
    pub dns: Option<DnsQuery>,
    /// TCP to the internet answered in this tick.
    pub tcp_ok: bool,
    /// The configured debounce: the gateway evidence needs this many ticks (`GatewayEvidence::min_ticks`).
    pub debounce_ticks: u32,
}

/// Counters of a closed episode that are not part of the public [`Episode`].
#[derive(Clone, Default)]
pub(in crate::analyze) struct EpFlags {
    /// The ISP hop was known in at least half of the ticks that have the episode state
    /// ([`ISP_KNOWN_ONE_IN`]): the layer verdict of the episode takes it (stage `cross_path`).
    pub isp_known: bool,
    /// The bad ticks and those with a router answer: the proof of a one-path layer verdict
    /// (`classify::one_path_verdict`, stage `cross_path`) and of an outage beyond the radio
    /// (stage `attribute`).
    pub gateway: GatewayEvidence,
    pub own: OwnTicks,
    pub bands: BTreeMap<String, u32>,
    pub hour_ticks: [u32; 24],
    /// The DNS queries of the episode ([`DnsFacts`], task 0224).
    pub dns: DnsFacts,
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
        self.own.add(t.own, t.self_traffic, t.late_s);
        // The tick has link (ingest skips the others); a discounted tick is no evidence. The
        // caller closed a stale episode already, so no gap ends the outage here.
        let discounted = discounted(t.own.any(), t.late_s.is_some());
        self.evidence.add(EvidenceTick {
            at: ts,
            state: t.state,
            answered: t.router_answered,
            hop_answered: t.hop_answered,
            discounted,
            router: t.router,
        });
        self.add_dns(&t, discounted);
        self.hour_ticks[t.hour] += 1;
        if let Some(band) = t.band {
            *self.bands.entry(band).or_default() += 1;
        }
        let state = crate::classify::without_unseen_hop(t.state, t.isp_known);
        count(&mut self.states, state);
        if !discounted {
            count(&mut self.states_not_discounted, state);
        }
        if t.isp_known {
            count(&mut self.hop_known, state);
        }
    }

    /// The gateway evidence of the open episode, to share each tick with the other paths
    /// (`classify::share_tick`).
    pub(in crate::analyze) fn evidence_mut(&mut self) -> &mut OutageEvidence {
        &mut self.evidence
    }

    /// Counts the DNS query and the TCP answer of a bad tick, with the failed queries of the good
    /// ticks before it ([`DnsLead`]). A query lost in a discounted tick does not count, as in the
    /// classifier's DNS memory (`classify::DnsMemory::record`).
    fn add_dns(&mut self, t: &BadTick, discounted: bool) {
        dns_tally::merge(&mut self.dns, self.dns_lead.take());
        if let Some(q) = t.dns.filter(|q| q.ok || !discounted) {
            self.dns_lead.note(q);
            dns_tally::add(&mut self.dns, q);
        }
        self.dns.tcp_ok += u32::from(t.tcp_ok);
    }

    /// A tick `s` that is not bad and not without link. A good one (`measured`) ends the outage: a
    /// later bad tick starts a new one. A tick without a result is no recovery: like a hole without
    /// ticks, it does not end the outage. `discounted`: the tick is no evidence
    /// (`classify::discounted`).
    pub(in crate::analyze) fn add_not_bad_tick(&mut self, s: &Sample, discounted: bool, measured: bool) {
        self.good_after_bad |= measured;
        self.dns_lead.good_tick(s, discounted, self.start.is_some());
    }

    /// A tick of `run` (with or without link): a new run clears the DNS streaks.
    pub(in crate::analyze) fn enter_run(&mut self, run: &str) {
        self.dns_lead.enter(run);
    }

    /// A tick without link: the DNS streaks end.
    pub(in crate::analyze) fn add_no_link_tick(&mut self) {
        self.dns_lead.no_link();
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
        self.dns_lead = open.dns_lead.clone();
        let mut dns = open.dns;
        self.dns_lead.known_only(&mut dns);
        let end_base = lb.max(st);
        let state = dominant_state(&open.states);
        let onset_state = onset_state(&open.states);
        let dom_band = open.bands.iter().max_by_key(|(_, c)| **c).map(|(k, _)| k.clone());
        let context = open_context(&open);
        // Discounted ticks named the state: it proves no layer (ADR 0010 rule 1).
        let named_by_discounted = dominant_state(&open.states_not_discounted) != state;
        let flags = EpFlags {
            isp_known: ISP_KNOWN_ONE_IN * ticks_of(&open.hop_known, state) >= ticks_of(&open.states, state),
            gateway: GatewayEvidence { discounted_named_state: named_by_discounted, ..open.evidence.gateway() },
            own: open.own,
            bands: open.bands,
            hour_ticks: open.hour_ticks,
            dns,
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
mod tests;

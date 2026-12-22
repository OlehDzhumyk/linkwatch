//! Stage `incidents`: overlapping episodes of different interfaces are one real-world event.
//!
//! An incident is a network incident only when one of its episodes counts by
//! [`Episode::is_network_caused`], the one rule that every surface shares. Observer incidents,
//! short speed-test-load incidents and inconclusive incidents are counted apart. The cause of a
//! network incident comes from its longest network-caused episode, never from an observer,
//! load-provoked or inconclusive episode.

use super::super::*;

/// Incident totals of a session.
#[derive(Debug, Default, PartialEq)]
pub(in crate::analyze) struct IncidentCounts {
    /// Every episode of the incident came from the observer.
    pub observer: u32,
    /// The incident has network episodes only during our own load (short speed-test drops).
    pub load: u32,
    /// The incident has no network-caused episode, and at least one inconclusive episode: the
    /// analyzer could not judge the element it would blame.
    pub inconclusive: u32,
    /// The incident has at least one network-caused episode.
    pub network: u32,
    /// Network incidents by the cause of their longest network-caused episode.
    pub by_cause: BTreeMap<String, u32>,
}

/// The report key of an episode cause.
pub(super) fn cause_key(v: Verdict) -> String {
    v.as_str().to_string()
}

/// Network-caused episodes per cause (the shared rule [`Episode::is_network_caused`]).
pub(in crate::analyze) fn cause_counts(episodes: &[Episode]) -> BTreeMap<String, u32> {
    let mut causes = BTreeMap::new();
    for e in episodes.iter().filter(|e| e.is_network_caused()) {
        *causes.entry(cause_key(e.cause)).or_default() += 1;
    }
    causes
}

/// The incident groups: index ranges of the episodes (sorted by start) that overlap in time,
/// until the next gap. The one overlap rule of a session: [`merge`], the M16 count of stage
/// `masking` and the evidence of the pack asks (`pack_rules::AskTimes`, task 0176) group with it
/// (task 0250). A span that starts before the one in front of it would join the wrong group.
pub(crate) fn groups(spans: impl IntoIterator<Item = (DateTime<Utc>, DateTime<Utc>)>) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut end: Option<DateTime<Utc>> = None;
    let mut last_start = DateTime::<Utc>::MIN_UTC;
    for (i, (start, stop)) in spans.into_iter().enumerate() {
        debug_assert!(last_start <= start, "span {i} starts at {start}, before the last one at {last_start}");
        last_start = start;
        match (end, out.last_mut()) {
            (Some(cur), Some(g)) if start < cur => {
                g.end = i + 1;
                end = Some(cur.max(stop));
            }
            _ => {
                out.push(i..i + 1);
                end = Some(stop);
            }
        }
    }
    out
}

/// What one incident group holds.
struct Group<'a> {
    /// The longest network-caused episode.
    longest_network: Option<&'a Episode>,
    all_observer: bool,
    has_inconclusive: bool,
}

impl<'a> Group<'a> {
    fn of(episodes: &'a [Episode]) -> Self {
        let mut g = Group { longest_network: None, all_observer: true, has_inconclusive: false };
        for e in episodes {
            g.all_observer &= e.origin == IncidentOrigin::Observer;
            g.has_inconclusive |= e.is_inconclusive();
            if e.is_network_caused() && g.longest_network.is_none_or(|l| e.duration_s > l.duration_s) {
                g.longest_network = Some(e);
            }
        }
        g
    }
}

/// The network incidents of `episodes` (sorted by start), in time order: the cause of each (its
/// longest network-caused episode, as [`merge`] counts it) and its episodes. The support pack
/// builds the evidence of its asks from them (task 0176).
pub(crate) fn network_incidents(episodes: &[Episode]) -> Vec<(Verdict, &[Episode])> {
    groups(episodes.iter().map(|e| (e.start, e.end)))
        .into_iter()
        .filter_map(|r| {
            let slice = &episodes[r];
            Group::of(slice).longest_network.map(|l| (l.cause, slice))
        })
        .collect()
}

/// What counted an incident in the totals of a session ([`IncidentCounts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncidentKind {
    Network,
    Observer,
    Inconclusive,
    /// Network episodes only during our own load (short speed-test drops).
    Load,
}

impl IncidentKind {
    /// The snake_case name (the daily summaries store it).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Observer => "observer",
            Self::Inconclusive => "inconclusive",
            Self::Load => "load",
        }
    }
}

/// One incident of a session (task 0326 round 2c: the daily summaries list them).
#[derive(Debug, Clone, PartialEq)]
pub struct IncidentSpan {
    /// The episodes of the incident: an index range of the episode list.
    pub episodes: std::ops::Range<usize>,
    pub kind: IncidentKind,
    /// The episode that names the incident: its longest network-caused episode (the cause in the
    /// totals), else its longest episode.
    pub named_by: usize,
}

/// Every incident of `episodes` (sorted by start), in time order, by the one overlap rule
/// ([`groups`]) and counted as [`merge`] counts it.
pub fn incident_spans(episodes: &[Episode]) -> Vec<IncidentSpan> {
    groups(episodes.iter().map(|e| (e.start, e.end)))
        .into_iter()
        .map(|r| {
            let slice = &episodes[r.clone()];
            let g = Group::of(slice);
            let longest = slice.iter().enumerate().fold(0, |b, (i, e)| if e.duration_s > slice[b].duration_s { i } else { b });
            let named = g.longest_network.and_then(|l| slice.iter().position(|e| std::ptr::eq(e, l))).unwrap_or(longest);
            IncidentSpan { kind: g.kind(), named_by: r.start + named, episodes: r }
        })
        .collect()
}

impl Group<'_> {
    /// The kind by the rule of [`IncidentCounts::record`] (the one place of it).
    fn kind(&self) -> IncidentKind {
        let mut c = IncidentCounts::default();
        c.record(self);
        match (c.network, c.observer, c.inconclusive) {
            (1.., _, _) => IncidentKind::Network,
            (_, 1.., _) => IncidentKind::Observer,
            (_, _, 1..) => IncidentKind::Inconclusive,
            _ => IncidentKind::Load,
        }
    }
}

/// Merge episodes (sorted by start) into incidents and count them.
pub(in crate::analyze) fn merge(episodes: &[Episode]) -> IncidentCounts {
    let mut out = IncidentCounts::default();
    for r in groups(episodes.iter().map(|e| (e.start, e.end))) {
        out.record(&Group::of(&episodes[r]));
    }
    out
}

impl IncidentCounts {
    fn record(&mut self, g: &Group) {
        if let Some(longest) = g.longest_network {
            self.network += 1;
            *self.by_cause.entry(cause_key(longest.cause)).or_default() += 1;
        } else if g.all_observer {
            self.observer += 1;
        } else if g.has_inconclusive {
            self.inconclusive += 1;
        } else {
            self.load += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::episode;
    use super::*;

    fn with(mut e: Episode, cause: Verdict, origin: IncidentOrigin, speedtest: bool) -> Episode {
        e.cause = cause;
        e.origin = origin;
        e.speedtest_active = speedtest;
        e
    }

    /// Task 0599: unsorted episodes would give wrong groups, so a test build stops on them.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "before the last one")]
    fn groups_reject_episodes_that_are_not_sorted_by_start() {
        let at = |s: i64| DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap();
        groups([(at(100), at(110)), (at(50), at(60))]);
    }

    #[test]
    fn incident_spans_group_and_name_as_the_totals_count() {
        let w = with(episode("wlo1", IfaceRole::Wifi, 100, 20, PathState::IspDown), Verdict::LineProblem, IncidentOrigin::Network, false);
        let e =
            with(episode("eth0", IfaceRole::Ethernet, 105, 5, PathState::IspDown), Verdict::WiredProblem, IncidentOrigin::Network, false);
        let obs = with(episode("wlo1", IfaceRole::Wifi, 500, 4, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Observer, false);
        let eps = [w, e, obs];
        let spans = incident_spans(&eps);
        let got: Vec<_> = spans.iter().map(|s| (s.episodes.clone(), s.kind, eps[s.named_by].cause)).collect();
        assert_eq!(got, vec![(0..2, IncidentKind::Network, Verdict::LineProblem), (2..3, IncidentKind::Observer, Verdict::WifiProblem)]);
        let c = merge(&eps);
        assert_eq!((c.network, c.observer), (1, 1));
    }

    #[test]
    fn overlapping_episodes_of_two_interfaces_are_one_incident_named_by_the_longest() {
        let w = with(episode("wlo1", IfaceRole::Wifi, 100, 20, PathState::IspDown), Verdict::LineProblem, IncidentOrigin::Network, false);
        let e =
            with(episode("eth0", IfaceRole::Ethernet, 105, 5, PathState::IspDown), Verdict::WiredProblem, IncidentOrigin::Network, false);
        let far = with(episode("wlo1", IfaceRole::Wifi, 500, 4, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, false);
        let c = merge(&[w, e, far]);
        assert_eq!(c.network, 2);
        assert_eq!(c.by_cause.get("line_problem"), Some(&1), "the longest episode names the first incident");
        assert_eq!(c.by_cause.get("wifi_problem"), Some(&1));
        assert!(!c.by_cause.contains_key("wired_problem"));
    }

    #[test]
    fn an_incident_with_one_network_episode_is_a_network_incident_named_by_that_episode() {
        let obs =
            with(episode("wlo1", IfaceRole::Wifi, 100, 20, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Observer, false);
        let net =
            with(episode("eth0", IfaceRole::Ethernet, 110, 5, PathState::LanDown), Verdict::WiredProblem, IncidentOrigin::Network, false);
        let c = merge(&[obs, net]);
        assert_eq!((c.observer, c.load, c.inconclusive, c.network), (0, 0, 0, 1));
        assert_eq!(c.by_cause.get("wired_problem"), Some(&1), "an observer episode never names the cause, even when it is the longest");
        assert!(!c.by_cause.contains_key("wifi_problem"));
    }

    #[test]
    fn a_load_episode_never_names_the_cause_of_a_network_incident() {
        let load = with(episode("wlo1", IfaceRole::Wifi, 100, 40, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, true);
        let net =
            with(episode("eth0", IfaceRole::Ethernet, 110, 5, PathState::IspDown), Verdict::LineProblem, IncidentOrigin::Network, false);
        let c = merge(&[load, net]);
        assert_eq!(c.network, 1);
        assert_eq!(c.by_cause.get("line_problem"), Some(&1));
        assert!(!c.by_cause.contains_key("wifi_problem"));
    }

    fn inconclusive(mut e: Episode) -> Episode {
        e.finding.attribution = attribution::Attribution::Inconclusive;
        e
    }

    #[test]
    fn an_inconclusive_incident_has_its_own_count_and_no_cause() {
        let inc = inconclusive(with(
            episode("wlo1", IfaceRole::Wifi, 100, 20, PathState::LanDown),
            Verdict::RouterProblem,
            IncidentOrigin::Network,
            false,
        ));
        let c = merge(&[inc]);
        assert_eq!((c.observer, c.load, c.inconclusive, c.network), (0, 0, 1, 0));
        assert!(c.by_cause.is_empty(), "an inconclusive incident is not a network fault of any layer");
    }

    #[test]
    fn a_network_episode_makes_the_incident_a_network_incident_even_next_to_an_inconclusive_one() {
        let inc = inconclusive(with(
            episode("wlo1", IfaceRole::Wifi, 100, 30, PathState::LanDown),
            Verdict::RouterProblem,
            IncidentOrigin::Network,
            false,
        ));
        let net =
            with(episode("eth0", IfaceRole::Ethernet, 105, 5, PathState::IspDown), Verdict::LineProblem, IncidentOrigin::Network, false);
        let c = merge(&[inc, net]);
        assert_eq!((c.inconclusive, c.network), (0, 1));
        assert_eq!(c.by_cause.get("line_problem"), Some(&1), "the inconclusive episode is longer but does not name the cause");
        assert!(!c.by_cause.contains_key("router_problem"));
    }

    #[test]
    fn an_inconclusive_episode_beats_a_load_episode_in_the_same_incident() {
        let inc = inconclusive(with(
            episode("wlo1", IfaceRole::Wifi, 100, 20, PathState::LanDown),
            Verdict::RouterProblem,
            IncidentOrigin::Network,
            false,
        ));
        let load =
            with(episode("eth0", IfaceRole::Ethernet, 105, 5, PathState::LanDown), Verdict::WiredProblem, IncidentOrigin::Network, true);
        let c = merge(&[inc, load]);
        assert_eq!((c.load, c.inconclusive, c.network), (0, 1, 0));
    }

    #[test]
    fn observer_only_and_load_only_incidents_are_counted_apart() {
        let obs =
            with(episode("wlo1", IfaceRole::Wifi, 100, 10, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Observer, false);
        let load = with(episode("wlo1", IfaceRole::Wifi, 300, 10, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, true);
        let long_load =
            with(episode("wlo1", IfaceRole::Wifi, 600, 60, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, true);
        let c = merge(&[obs, load, long_load]);
        assert_eq!(
            (c.observer, c.load, c.inconclusive, c.network),
            (1, 1, 0, 1),
            "a load drop longer than 45 s is not provoked by the test"
        );
    }

    #[test]
    fn the_shared_rule_counts_network_attributions_only_without_observer_origin_or_load() {
        use attribution::Attribution as A;
        let cases = [
            (A::Network, true, false),
            (A::NetworkDespiteHost, true, false),
            (A::HostAndNetwork, true, false),
            (A::ObserverLikely, false, false),
            (A::ObserverConfirmed, false, false),
            (A::Inconclusive, false, true),
        ];
        for (attribution, network, inconclusive) in cases {
            let mut e =
                with(episode("eth0", IfaceRole::Ethernet, 0, 20, PathState::IspDown), Verdict::LineProblem, IncidentOrigin::Network, false);
            e.finding.attribution = attribution;
            assert_eq!((e.is_network_caused(), e.is_inconclusive()), (network, inconclusive), "{attribution:?}");
            // The origin `Observer` and the speed-test load take the episode out of both rules.
            let mut obs = e.clone();
            obs.origin = IncidentOrigin::Observer;
            assert_eq!((obs.is_network_caused(), obs.is_inconclusive()), (false, false), "{attribution:?} with observer origin");
            let mut load = e.clone();
            load.speedtest_active = true;
            load.duration_s = 30.0;
            assert_eq!((load.is_network_caused(), load.is_inconclusive()), (false, false), "{attribution:?} during a speed test");
        }
    }

    #[test]
    fn no_episodes_no_incidents() {
        assert_eq!(merge(&[]), IncidentCounts::default());
        assert!(cause_counts(&[]).is_empty());
    }

    #[test]
    fn cause_counts_skip_observer_load_and_inconclusive_episodes_and_name_a_missing_cause_unknown() {
        let net = with(episode("wlo1", IfaceRole::Wifi, 0, 5, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, false);
        let obs = with(episode("wlo1", IfaceRole::Wifi, 100, 5, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Observer, false);
        let load = with(episode("wlo1", IfaceRole::Wifi, 200, 5, PathState::LanDown), Verdict::WifiProblem, IncidentOrigin::Network, true);
        let mut unknown = episode("wlo1", IfaceRole::Wifi, 300, 5, PathState::LanDown);
        unknown.origin = IncidentOrigin::Network;
        let inc = inconclusive(with(
            episode("wlo1", IfaceRole::Wifi, 400, 5, PathState::LanDown),
            Verdict::RouterProblem,
            IncidentOrigin::Network,
            false,
        ));
        let c = cause_counts(&[net, obs, load, unknown, inc]);
        assert_eq!(c.get("wifi_problem"), Some(&1));
        assert_eq!(c.get("unknown"), Some(&1));
        assert_eq!(c.len(), 2);
    }
}

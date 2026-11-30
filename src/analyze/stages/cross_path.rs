//! Stage `cross_path`: what were the other interfaces doing during each episode?
//!
//! The answer is the episode `cause` (the layer verdict of [`crate::classify::verdict`]) and the
//! list of other paths that failed too, which the `facts` stage hands to the attribution.

use super::super::engine::IfAcc;
use super::super::*;
use super::episodes::Tracked;
use super::windows::overlapping;

/// The cross-path result for one episode.
pub(in crate::analyze) struct PathContext {
    pub cause: Verdict,
    /// Other interfaces whose outage covers a real part of this one.
    pub others: Vec<attribution::OtherFailure>,
    /// Other interfaces that had link and traffic during the episode (so they could be compared).
    pub comparable: u32,
}

/// One result per episode, in the order of `episodes`.
///
/// Another path counts as failing too only when its outage covers a real part (at least half,
/// or 3 ticks) of this one; a 1-tick blip there must not flip the cause. Every other comparable
/// path that is not failing counts as fine, so the layer verdict sees the whole picture
/// ("a path is still fine") as the live loop does. A wired path that lost its carrier just
/// before the episode counts as failing (`LinkDown`): see [`link_lost_paths`].
///
/// `hop` tells for each episode start whether the ISP hop was known then ([`HopKnown`]).
pub(in crate::analyze) fn analyze(
    episodes: &[Tracked],
    ifs: &BTreeMap<String, IfAcc>,
    hop: &HopKnown,
    tick_s: f64,
) -> Vec<PathContext> {
    let sorted = episodes.windows(2).all(|w| w[0].0.start <= w[1].0.start);
    let longest = episodes.iter().map(|(e, _)| e.end - e.start).max().unwrap_or_else(Duration::zero);
    episodes
        .iter()
        .map(|(ep, _)| {
            let need = overlap_needed_s(ep.duration_s, tick_s);
            let isp_known = hop.at(ep.start);
            let failing: Vec<&Tracked> = overlap_candidates(episodes, ep, sorted, longest)
                .iter()
                .filter(|(o, _)| o.iface != ep.iface && o.start < ep.end && ep.start < o.end)
                .filter(|(o, _)| overlap_s(o, ep) >= need)
                .collect();
            let fine = comparable_paths(ep, ifs);
            let lost = link_lost_paths(ep, ifs, &failing);
            let mut others: Vec<attribution::OtherFailure> = failing
                .iter()
                .map(|(o, f)| attribution::OtherFailure { iface: o.iface.clone(), role: o.role, self_traffic: f.self_traffic > 0 })
                .collect();
            others.extend(lost.iter().map(|(n, role)| attribution::OtherFailure {
                iface: (*n).to_string(),
                role: *role,
                self_traffic: false,
            }));
            PathContext {
                cause: decide(ep.role, ep.state, &other_states(&failing, &fine, &lost, ep), fine.len() + lost.len(), isp_known),
                others,
                comparable: fine.len() as u32,
            }
        })
        .collect()
}

/// Rewrites the shown state of every episode that started while the ISP hop was not known
/// ([`HopKnown`]): a recorded `isp_down` there is `wan_down`, as the live loop and
/// `--reclassify` now record it (ADR 0009). Call it before [`analyze`], so the cause, the
/// incident and every surface see the same state.
pub(in crate::analyze) fn demote_unseen_hop(episodes: &mut [Tracked], hop: &HopKnown) {
    for (ep, _) in episodes.iter_mut() {
        let isp_known = hop.at(ep.start);
        ep.state = crate::classify::without_unseen_hop(ep.state, isp_known);
        ep.onset_state = crate::classify::without_unseen_hop(ep.onset_state, isp_known);
    }
}

/// When the ISP hop was known, run by run (ADR 0009). A run (`Envelope::run`) knows the hop from
/// the first sample in which the hop answered to the last sample of the run. A new run starts
/// without it. The live loop (`run/tick/hop.rs`) and `--reclassify` (`analyze::reclassify`) use
/// the same rule, so the three agree on one session.
///
/// The runs of a session follow each other in time, so the time of an episode start names its
/// run. Limit: after a clock step back, a run can overlap an earlier one in time.
#[derive(Default, Clone)]
pub(in crate::analyze) struct HopKnown {
    runs: Vec<RunHop>,
}

#[derive(Clone)]
struct RunHop {
    run: String,
    last: DateTime<Utc>,
    first_ok: Option<DateTime<Utc>>,
}

impl HopKnown {
    /// Notes one sample of run `run` at `ts`; `hop_ok`: the ISP hop answered in it.
    pub(in crate::analyze) fn feed(&mut self, run: &str, ts: DateTime<Utc>, hop_ok: bool) {
        let i = match self.runs.iter().rposition(|r| r.run == run) {
            Some(i) => i,
            None => {
                self.runs.push(RunHop { run: run.to_string(), last: ts, first_ok: None });
                self.runs.len() - 1
            }
        };
        let r = &mut self.runs[i];
        r.last = r.last.max(ts);
        if hop_ok {
            r.first_ok = Some(r.first_ok.map_or(ts, |f| f.min(ts)));
        }
    }

    /// The hop was known at `t`: a run that covers `t` saw the hop answer at or before `t`.
    pub(in crate::analyze) fn at(&self, t: DateTime<Utc>) -> bool {
        self.runs.iter().any(|r| r.first_ok.is_some_and(|f| f <= t && t <= r.last))
    }
}

/// The episodes that can overlap `ep`, in their order. With episodes sorted by start (as stage
/// `episodes` leaves them), only those that start before `ep` ends and at most `longest` before
/// it starts can; the caller still checks the overlap. Unsorted input gets the whole list.
fn overlap_candidates<'a>(episodes: &'a [Tracked], ep: &Episode, sorted: bool, longest: Duration) -> &'a [Tracked] {
    if !sorted {
        return episodes;
    }
    let lo = episodes.partition_point(|(o, _)| o.start + longest <= ep.start);
    let hi = episodes.partition_point(|(o, _)| o.start < ep.end);
    &episodes[lo..hi.max(lo)]
}

/// Sets the `cause` of every episode. `paths` is the result of [`analyze`] on the same
/// episodes; unequal lengths are a defect of the caller, so this stops instead of leaving the
/// last episodes without a cause.
pub(in crate::analyze) fn set_causes(episodes: &mut [Tracked], paths: &[PathContext]) {
    assert_eq!(episodes.len(), paths.len(), "cross_path: one result per episode");
    for ((ep, _), path) in episodes.iter_mut().zip(paths) {
        ep.cause = Some(path.cause);
    }
}

/// Seconds of overlap another path's episode needs to count as "failing too".
fn overlap_needed_s(duration_s: f64, tick_s: f64) -> f64 {
    (duration_s / 2.0).min(3.0 * tick_s).max(tick_s * 0.99)
}

fn overlap_s(a: &Episode, b: &Episode) -> f64 {
    (a.end.min(b.end) - a.start.max(b.start)).num_milliseconds() as f64 / 1000.0
}

/// Other paths that were connected during this episode (ticks with link in its time, and no
/// span without link in it), with the role of each. A path that had ticks only on another day
/// says nothing about this episode.
fn comparable_paths<'a>(ep: &Episode, ifs: &'a BTreeMap<String, IfAcc>) -> Vec<(&'a str, IfaceRole)> {
    ifs.iter()
        .filter(|(n, a)| **n != ep.iface && overlapping(&a.coverage, ep, |(s, e)| (*s, *e)).next().is_some())
        .filter(|(_, a)| overlapping(&a.no_link, ep, |(s, e, _)| (*s, *e)).next().is_none())
        .map(|(n, a)| (n.as_str(), a.role.unwrap_or(IfaceRole::Other)))
        .collect()
}

/// Other paths that had no link or address during the episode but took part in the verdict
/// anyway: the live rule `classify::takes_part_in_verdict` says a wired path that lost carrier
/// a few seconds before still counts. A router failure drops all links within seconds; the
/// cable is then a witness against the router, not an unused port. Paths that already have a
/// failing episode here are left out (they are in `failing`).
fn link_lost_paths<'a>(ep: &Episode, ifs: &'a BTreeMap<String, IfAcc>, failing: &[&Tracked]) -> Vec<(&'a str, IfaceRole)> {
    ifs.iter()
        .filter(|(n, _)| **n != ep.iface && !failing.iter().any(|(o, _)| o.iface == **n))
        .filter(|(_, a)| {
            let role = a.role.unwrap_or(IfaceRole::Other);
            // The earliest tick of the overlap is the most favourable one: the window only closes.
            overlapping(&a.no_link, ep, |(s, e, _)| (*s, *e))
                .any(|(s, _, last)| crate::classify::takes_part_in_verdict(role, false, *last, (*s).max(ep.start)))
        })
        .map(|(n, a)| (n.as_str(), a.role.unwrap_or(IfaceRole::Other)))
        .collect()
}

/// The state of every other path during the episode: one entry per path. A path with a failing
/// episode here shows that episode's state (the longest overlap wins when it has several); a
/// path that just lost its link is `LinkDown`; every other comparable path is fine.
fn other_states(failing: &[&Tracked], fine: &[(&str, IfaceRole)], lost: &[(&str, IfaceRole)], ep: &Episode) -> Vec<(IfaceRole, PathState)> {
    let mut by_iface: BTreeMap<&str, (f64, IfaceRole, PathState)> = BTreeMap::new();
    for (o, _) in failing {
        let ov = overlap_s(o, ep);
        let best = by_iface.entry(o.iface.as_str()).or_insert((ov, o.role, o.state));
        if ov > best.0 {
            *best = (ov, o.role, o.state);
        }
    }
    let mut states: Vec<(IfaceRole, PathState)> = by_iface.values().map(|(_, r, s)| (*r, *s)).collect();
    states.extend(fine.iter().filter(|(n, _)| !by_iface.contains_key(n)).map(|(_, r)| (*r, PathState::Ok)));
    states.extend(lost.iter().map(|(_, r)| (*r, PathState::LinkDown)));
    states
}

/// The cause of one episode from the states of all other paths, failing and fine.
/// `comparable` is the number of other paths that took part during the episode.
fn decide(role: IfaceRole, state: PathState, others: &[(IfaceRole, PathState)], comparable: usize, isp_known: bool) -> Verdict {
    if comparable == 0 {
        Verdict::SinglePath
    } else {
        let mut st = others.to_vec();
        st.push((role, state));
        crate::classify::verdict(&st, isp_known)
    }
}

#[cfg(test)]
mod tests {
    use super::super::episodes::EpFlags;
    use super::super::fixtures::{episode, t0, tracked};
    use super::*;

    /// A path with `ticks` ticks and link for a day on both sides of [`t0`].
    fn acc(ticks: u64) -> IfAcc {
        IfAcc { ticks, coverage: vec![(t0() - Duration::days(1), t0() + Duration::days(1))], ..Default::default() }
    }

    fn acc_role(ticks: u64, role: IfaceRole) -> IfAcc {
        IfAcc { role: Some(role), ..acc(ticks) }
    }

    /// Two Wi-Fi adapters and one cable, all with link.
    fn three_paths() -> BTreeMap<String, IfAcc> {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("wlo2".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("eth0".to_string(), acc_role(100, IfaceRole::Ethernet));
        ifs
    }

    /// One run that saw the ISP hop answer at `first_ok` and lasts 30 days after it.
    fn hop_from(first_ok: DateTime<Utc>) -> HopKnown {
        let mut h = HopKnown::default();
        h.feed("r", first_ok, true);
        h.feed("r", first_ok + Duration::days(30), false);
        h
    }

    #[test]
    fn the_isp_hop_is_known_from_its_first_answer_to_the_end_of_that_run() {
        let at = |s: i64| t0() + Duration::seconds(s);
        let mut h = HopKnown::default();
        h.feed("r1", at(0), false);
        h.feed("r1", at(10), true);
        h.feed("r1", at(100), false);
        h.feed("r2", at(200), false);
        h.feed("r2", at(300), false);
        h.feed("r3", at(400), false);
        h.feed("r3", at(450), true);
        h.feed("r3", at(500), false);
        let known: Vec<i64> = (0..=500).step_by(50).filter(|s| h.at(at(*s))).collect();
        assert_eq!(known, [50, 100, 450, 500], "r1 after its answer, not r2, r3 after its answer");
        assert!(!h.at(at(9)) && h.at(at(10)));
    }

    #[test]
    fn needed_overlap_is_half_the_episode_capped_at_three_ticks() {
        assert!((overlap_needed_s(1.0, 1.0) - 0.99).abs() < 1e-9, "never less than one tick");
        assert!((overlap_needed_s(4.0, 1.0) - 2.0).abs() < 1e-9);
        assert!((overlap_needed_s(100.0, 1.0) - 3.0).abs() < 1e-9);
        assert!((overlap_needed_s(100.0, 5.0) - 15.0).abs() < 1e-9);
    }

    #[test]
    fn cause_without_a_comparable_path_is_single_path() {
        assert_eq!(decide(IfaceRole::Wifi, PathState::LanDown, &[], 0, true), Verdict::SinglePath);
    }

    #[test]
    fn cause_of_a_lone_failure_names_the_failing_kind_of_path() {
        let wired_ok = [(IfaceRole::Ethernet, PathState::Ok)];
        let wifi_ok = [(IfaceRole::Wifi, PathState::Ok)];
        assert_eq!(decide(IfaceRole::Wifi, PathState::LanDown, &wired_ok, 1, true), Verdict::WifiProblem);
        assert_eq!(decide(IfaceRole::Ethernet, PathState::LanDown, &wifi_ok, 1, true), Verdict::WiredProblem);
    }

    #[test]
    fn cause_of_a_joint_failure_comes_from_the_layer_verdict() {
        let others = [(IfaceRole::Ethernet, PathState::WanDown)];
        assert_eq!(decide(IfaceRole::Wifi, PathState::WanDown, &others, 1, true), Verdict::InternetProblem);
        assert_eq!(decide(IfaceRole::Wifi, PathState::WanDown, &others, 1, false), Verdict::UpstreamProblem);
    }

    #[test]
    fn fs_a04_joint_outage_gives_a_line_problem_and_names_the_other_path() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let mut eth = episode("eth0", IfaceRole::Ethernet, 10, 8, PathState::IspDown);
        eth.ticks = 8;
        let flags = EpFlags { self_traffic: 2, ..Default::default() };
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 10, 8, PathState::IspDown)), (eth, flags)];
        let out = analyze(&eps, &ifs, &hop_from(t0()), 1.0);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].cause, Verdict::LineProblem);
        assert_eq!(out[0].comparable, 1);
        assert_eq!(out[0].others.len(), 1);
        assert_eq!(out[0].others[0].iface, "eth0");
        assert!(out[0].others[0].self_traffic, "the flag of the other episode is passed on");
        assert!(!out[1].others[0].self_traffic);
    }

    #[test]
    fn the_isp_hop_is_known_only_for_episodes_after_its_first_answer() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 0, 600, PathState::WanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 0, 600, PathState::WanDown)),
        ];
        let later = hop_from(t0() + Duration::seconds(600));
        assert_eq!(analyze(&eps, &ifs, &later, 1.0)[0].cause, Verdict::UpstreamProblem, "the hop answered only after the episode");
        assert_eq!(analyze(&eps, &ifs, &HopKnown::default(), 1.0)[0].cause, Verdict::UpstreamProblem);
        assert_eq!(analyze(&eps, &ifs, &hop_from(t0()), 1.0)[0].cause, Verdict::InternetProblem, "known from the episode start");
    }

    #[test]
    fn a_path_counts_only_when_it_was_present_during_the_episode() {
        // The cable appears on day 3; the Wi-Fi drop is on day 1.
        let day = |d: i64| t0() + Duration::days(d);
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert(
            "eth0".to_string(),
            IfAcc { ticks: 100, role: Some(IfaceRole::Ethernet), coverage: vec![(day(2), day(3))], ..Default::default() },
        );
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 600, 30, PathState::WanDown))];
        let out = analyze(&eps, &ifs, &hop_from(t0()), 1.0);
        assert_eq!(out[0].cause, Verdict::SinglePath);
        assert_eq!(out[0].comparable, 0);
        // Present across the drop: a Wi-Fi problem.
        ifs.get_mut("eth0").unwrap().coverage = vec![(t0(), day(3))];
        assert_eq!(analyze(&eps, &ifs, &hop_from(t0()), 1.0)[0].cause, Verdict::WifiProblem);
    }

    #[test]
    fn a_one_tick_blip_on_the_other_path_does_not_flip_the_cause() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 20, 1, PathState::LanDown)),
        ];
        let out = analyze(&eps, &ifs, &hop_from(t0()), 1.0);
        assert!(out[0].others.is_empty());
        assert_eq!(out[0].cause, Verdict::WifiProblem);
    }

    #[test]
    fn a_path_without_link_during_the_episode_is_not_comparable() {
        let mut other = acc(100);
        other.no_link.push((t0() + Duration::seconds(5), t0() + Duration::seconds(40), None));
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), other);
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 10, 8, PathState::LanDown))];
        let out = analyze(&eps, &ifs, &hop_from(t0()), 1.0);
        assert_eq!(out[0].comparable, 0);
        assert_eq!(out[0].cause, Verdict::SinglePath);
    }

    #[test]
    fn two_wifi_adapters_down_next_to_a_good_cable_are_a_wifi_problem() {
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("wlo2", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
        ];
        let out = analyze(&eps, &three_paths(), &hop_from(t0()), 1.0);
        assert_eq!((out[0].cause, out[1].cause), (Verdict::WifiProblem, Verdict::WifiProblem));
        assert_eq!(out[0].comparable, 2, "the failing path and the good cable are both comparable");
        assert_eq!(out[0].others.len(), 1);
    }

    #[test]
    fn a_wifi_and_a_cable_down_next_to_a_good_wifi_are_mixed() {
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 10, 20, PathState::IspDown)),
        ];
        let out = analyze(&eps, &three_paths(), &hop_from(t0()), 1.0);
        assert_eq!((out[0].cause, out[1].cause), (Verdict::Mixed, Verdict::Mixed));
    }

    #[test]
    fn all_three_paths_down_at_the_router_are_a_router_problem() {
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("wlo2", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 10, 20, PathState::LanDown)),
        ];
        let out = analyze(&eps, &three_paths(), &hop_from(t0()), 1.0);
        assert!(out.iter().all(|c| c.cause == Verdict::RouterProblem));
    }

    #[test]
    fn a_path_with_two_overlapping_episodes_counts_once() {
        // The cable has two episodes inside the Wi-Fi one. It is one failing path, and the
        // second Wi-Fi adapter is fine: the cause is still "Wi-Fi and cable down, Wi-Fi fine".
        let mut ifs = three_paths();
        ifs.remove("wlo2");
        ifs.insert("wlo2".to_string(), acc_role(100, IfaceRole::Wifi));
        let eps = [
            tracked(episode("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 10, 8, PathState::LanDown)),
            tracked(episode("eth0", IfaceRole::Ethernet, 20, 8, PathState::LanDown)),
        ];
        let out = analyze(&eps, &ifs, &hop_from(t0()), 1.0);
        assert_eq!(out[0].cause, Verdict::Mixed);
    }

    /// The cable lost carrier at `lost_s` (last carrier one tick before) and stays down to `back_s`.
    fn cable_lost(lost_s: i64, back_s: i64) -> BTreeMap<String, IfAcc> {
        let mut eth = acc_role(100, IfaceRole::Ethernet);
        eth.no_link.push((t0() + Duration::seconds(lost_s), t0() + Duration::seconds(back_s), Some(t0() + Duration::seconds(lost_s - 1))));
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("eth0".to_string(), eth);
        ifs
    }

    #[test]
    fn a_cable_that_lost_link_with_the_wifi_makes_a_router_problem() {
        // Router reboot: Wi-Fi disassociates (LinkDown episode), the cable loses carrier too.
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 100, 40, PathState::LinkDown))];
        let out = analyze(&eps, &cable_lost(100, 160), &hop_from(t0()), 1.0);
        assert_eq!(out[0].cause, Verdict::RouterProblem);
        assert_eq!(out[0].others.len(), 1, "the cable counts as failing too for the attribution");
        assert_eq!(out[0].others[0].iface, "eth0");
        assert_eq!(out[0].comparable, 0, "it is not a fine path");
    }

    #[test]
    #[should_panic(expected = "one result per episode")]
    fn set_causes_stops_when_an_episode_has_no_result() {
        let mut eps = [tracked(episode("wlo1", IfaceRole::Wifi, 200, 20, PathState::LinkDown))];
        set_causes(&mut eps, &[]);
    }

    #[test]
    fn a_cable_unplugged_long_before_is_not_a_witness() {
        // Same shape as the live test: the cable went down 100 s before the Wi-Fi episode.
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 200, 20, PathState::LinkDown))];
        let out = analyze(&eps, &cable_lost(100, 300), &hop_from(t0()), 1.0);
        assert_eq!(out[0].cause, Verdict::SinglePath);
        assert!(out[0].others.is_empty());
    }

    #[test]
    fn a_cable_lost_three_seconds_before_the_wifi_episode_counts() {
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 103, 20, PathState::LinkDown))];
        assert_eq!(analyze(&eps, &cable_lost(100, 160), &hop_from(t0()), 1.0)[0].cause, Verdict::RouterProblem);
        // 20 s before is outside the window.
        let eps = [tracked(episode("wlo1", IfaceRole::Wifi, 120, 20, PathState::LinkDown))];
        assert_eq!(analyze(&eps, &cable_lost(100, 160), &hop_from(t0()), 1.0)[0].cause, Verdict::SinglePath);
    }
}

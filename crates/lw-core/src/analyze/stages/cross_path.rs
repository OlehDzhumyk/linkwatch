//! Stage `cross_path`: what were the other interfaces doing during each episode?
//!
//! The answer is the episode `cause` (the layer verdict of [`crate::classify::verdict`]) and the
//! list of other paths that failed too. Stage `attribute` puts the cause into the episode and
//! hands the list to the attribution.

use super::super::accs::{LinkAcc, Parts};
use super::super::*;
use super::episodes::ClosedEp;
use super::windows::overlapping;
use crate::analyze::limits::CROSS_PATH_OVERLAP_SHARE;
use crate::classify::{self, VerdictPath};

/// The cross-path result for one episode.
pub(in crate::analyze) struct PathContext {
    pub cause: Verdict,
    /// Other interfaces whose outage covers a real part of this one.
    pub others: Vec<attribution::OtherFailure>,
    /// Other interfaces that had link and traffic during the episode (so they could be compared).
    pub comparable: u32,
    /// Another path says something about the router: it did not fail, or it failed beyond the router
    /// and the router answered it in the outage. That is evidence, not the proof of ADR 0010.
    pub witness: bool,
    /// No other path took part (none failing with it, none comparable, none that just lost link):
    /// the cause comes from this path alone (`classify::one_path_verdict`, ADR 0010).
    pub alone: bool,
    /// Only some of the failing paths prove the layer (`classify::part_proven`, ADR 0027).
    pub part_proven: bool,
}

/// One result per episode, in the order of `episodes`.
///
/// Another path counts as failing too only when its outages cover a share of this one
/// ([`CROSS_PATH_OVERLAP_SHARE`]); a short blip there must not flip the cause of a long outage. Every other comparable
/// path that is not failing counts as fine, so the layer verdict sees the whole picture
/// ("a path is still fine") as the live loop does. A wired path that lost its carrier just
/// before the episode counts as failing (`LinkDown`): see [`link_lost_paths`].
///
/// The layer verdict takes `EpFlags::isp_known`: whether the ISP hop was known in the ticks
/// that gave the episode its state (stage `episodes`).
pub(in crate::analyze) fn analyze(episodes: &[ClosedEp], links: &Parts<LinkAcc>, tick_s: f64) -> Vec<PathContext> {
    let sorted = episodes.windows(2).all(|w| w[0].start <= w[1].start);
    let longest = episodes.iter().map(|e| e.end - e.start).max().unwrap_or_else(Duration::zero);
    episodes
        .iter()
        .map(|ep| {
            let failing = failing_too(overlap_candidates(episodes, ep, sorted, longest), ep, tick_s);
            let fine = comparable_paths(ep, links, tick_s);
            let lost = link_lost_paths(ep, links, &failing);
            let mut others: Vec<attribution::OtherFailure> = failing
                .iter()
                .map(|o| attribution::OtherFailure { iface: o.iface.clone(), role: o.role, self_traffic: o.flags.own.self_traffic > 0 })
                .collect();
            others.extend(lost.iter().map(|(n, role)| attribution::OtherFailure {
                iface: (*n).to_string(),
                role: *role,
                self_traffic: false,
            }));
            // Every other path that took part: failing (also one whose link went away later in
            // the episode), just without link, or fine. Without any, the episode is alone.
            let other = other_paths(&failing, &fine, &lost, ep);
            let witness = other.iter().any(|p| p.state == PathState::Ok) || failing.iter().any(|o| router_answered(o));
            let alone = other.is_empty();
            let paths: Vec<VerdictPath> = other.into_iter().chain([verdict_path(ep)]).collect();
            PathContext {
                // The rule of the live verdict. Without another path the episode is alone.
                cause: classify::verdict_of(&paths, ep.flags.isp_known),
                others,
                comparable: fine.len() as u32,
                witness,
                alone,
                part_proven: classify::part_proven(&paths),
            }
        })
        .collect()
}

/// The episode failed beyond the router, and the router answered in it.
fn router_answered(o: &ClosedEp) -> bool {
    classify::GatewayEvidence::is_beyond_router_state(o.state) && o.flags.gateway.answered > 0
}

/// The episodes that can overlap `ep`, in their order. With episodes sorted by start (as stage
/// `episodes` leaves them), only those that start before `ep` ends and at most `longest` before
/// it starts can; the caller still checks the overlap. Unsorted input gets the whole list.
fn overlap_candidates<'a>(episodes: &'a [ClosedEp], ep: &ClosedEp, sorted: bool, longest: Duration) -> &'a [ClosedEp] {
    if !sorted {
        return episodes;
    }
    let lo = episodes.partition_point(|o| o.start + longest <= ep.start);
    let hi = episodes.partition_point(|o| o.start < ep.end);
    &episodes[lo..hi.max(lo)]
}

/// The episodes of other paths that count as failing too: those of each path whose outages
/// together cover [`CROSS_PATH_OVERLAP_SHARE`] of `ep`, at least one tick (task 0496).
fn failing_too<'a>(candidates: &'a [ClosedEp], ep: &ClosedEp, tick_s: f64) -> Vec<&'a ClosedEp> {
    let need = (ep.duration_s * CROSS_PATH_OVERLAP_SHARE).max(tick_s * 0.99);
    let overlapping: Vec<&ClosedEp> = candidates.iter().filter(|o| o.iface != ep.iface && o.start < ep.end && ep.start < o.end).collect();
    let mut by_iface: BTreeMap<&str, f64> = BTreeMap::new();
    for o in &overlapping {
        *by_iface.entry(o.iface.as_str()).or_default() += overlap_s(o, ep);
    }
    overlapping.into_iter().filter(|o| by_iface[o.iface.as_str()] >= need).collect()
}

fn overlap_s(a: &ClosedEp, b: &ClosedEp) -> f64 {
    (a.end.min(b.end) - a.start.max(b.start)).num_milliseconds() as f64 / 1000.0
}

/// Other paths that were connected during this episode (ticks with link in its time, and no
/// span without link in it), with the role of each. A path that had ticks only on another day
/// says nothing about this episode. A path that cannot tell in the time of the episode
/// ([`LinkAcc::witness`]) is not good either: nobody knows it.
fn comparable_paths<'a>(ep: &ClosedEp, links: &Parts<'a, LinkAcc>, tick_s: f64) -> Vec<(&'a str, IfaceRole)> {
    // The ticks of two paths in one second can differ by some ms: half a tick decides which is which.
    let half = Duration::milliseconds((tick_s * 500.0) as i64);
    let (lo, hi) = (ep.start - half, ep.end - half);
    links
        .iter()
        .filter(|(n, a)| **n != ep.iface && overlapping(&a.coverage, (ep.start, ep.end), |(s, e)| (*s, *e)).next().is_some())
        .filter(|(_, a)| overlapping(&a.no_link, (ep.start, ep.end), |(s, e, _)| (*s, *e)).next().is_none())
        .filter(|(_, a)| a.witness.can_tell(lo, hi))
        .map(|(n, a)| (*n, a.role.unwrap_or(IfaceRole::Other)))
        .collect()
}

/// Other paths that had no link or address during the episode but took part in the verdict
/// anyway: the live rule `classify::takes_part_in_verdict` says a wired path that lost carrier
/// a few seconds before still counts. A router failure drops all links within seconds; the
/// cable is then a witness against the router, not an unused port. Paths that already have a
/// failing episode here are left out (they are in `failing`).
fn link_lost_paths<'a>(ep: &ClosedEp, links: &Parts<'a, LinkAcc>, failing: &[&ClosedEp]) -> Vec<(&'a str, IfaceRole)> {
    links
        .iter()
        .filter(|(n, _)| **n != ep.iface && !failing.iter().any(|o| o.iface == **n))
        .filter(|(_, a)| {
            let role = a.role.unwrap_or(IfaceRole::Other);
            // The earliest tick of the overlap is the most favourable one: the window only closes.
            overlapping(&a.no_link, (ep.start, ep.end), |(s, e, _)| (*s, *e))
                .any(|(s, _, last)| classify::takes_part_in_verdict(role, false, *last, (*s).max(ep.start)))
        })
        .map(|(n, a)| (*n, a.role.unwrap_or(IfaceRole::Other)))
        .collect()
}

/// An episode as a path of the verdict: its state with its own evidence (`EpFlags::gateway`).
fn verdict_path(ep: &ClosedEp) -> VerdictPath {
    VerdictPath { gateway: ep.flags.gateway, ..VerdictPath::new(ep.role, ep.state) }
}

/// Every other path during the episode: one entry per path. A path with a failing episode here
/// shows that episode's state and evidence (the longest overlap wins when it has several); a
/// path that just lost its link is `LinkDown`; every other comparable path is fine.
fn other_paths(failing: &[&ClosedEp], fine: &[(&str, IfaceRole)], lost: &[(&str, IfaceRole)], ep: &ClosedEp) -> Vec<VerdictPath> {
    let mut by_iface: BTreeMap<&str, (f64, VerdictPath)> = BTreeMap::new();
    for o in failing {
        let ov = overlap_s(o, ep);
        let best = by_iface.entry(o.iface.as_str()).or_insert((ov, verdict_path(o)));
        if ov > best.0 {
            *best = (ov, verdict_path(o));
        }
    }
    let mut paths: Vec<VerdictPath> = by_iface.values().map(|(_, p)| *p).collect();
    paths.extend(fine.iter().filter(|(n, _)| !by_iface.contains_key(n)).map(|(_, r)| VerdictPath::new(*r, PathState::Ok)));
    paths.extend(lost.iter().map(|(_, r)| VerdictPath::new(*r, PathState::LinkDown)));
    paths
}

impl Episode {
    /// Whether the fault of this episode is beyond the radio, from what this stage decided
    /// (ADR 0010, task 0375). One path alone with a state beyond the router gets `SinglePath` from
    /// `classify::verdict_of` only when the router did not answer enough, and two paths get
    /// `RouterOrBeyond` (ADR 0027): then the state is no proof. `dns_down` needs an answer over the radio, so it stays.
    pub(crate) fn failed_beyond_radio(&self) -> bool {
        let alone = self.one_path && self.cause == Verdict::SinglePath && self.state != PathState::DnsDown;
        let unproven = alone || self.cause == Verdict::RouterOrBeyond;
        classify::GatewayEvidence::is_beyond_router_state(self.state) && !unproven
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{closed, episode, t0};
    use super::*;

    /// A path with `ticks` ticks and link for a day on both sides of [`t0`].
    fn acc(ticks: u64) -> LinkAcc {
        LinkAcc { ticks, coverage: vec![(t0() - Duration::days(1), t0() + Duration::days(1))], ..Default::default() }
    }

    fn acc_role(ticks: u64, role: IfaceRole) -> LinkAcc {
        let mut a = acc(ticks);
        a.role = Some(role);
        a
    }

    /// Two Wi-Fi adapters and one cable, all with link.
    /// The stage input: the link part of every path by name.
    fn view(ifs: &BTreeMap<String, LinkAcc>) -> Parts<'_, LinkAcc> {
        ifs.iter().map(|(n, a)| (n.as_str(), a)).collect()
    }

    fn three_paths() -> BTreeMap<String, LinkAcc> {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("wlo2".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("eth0".to_string(), acc_role(100, IfaceRole::Ethernet));
        ifs
    }

    /// Task 0496 f3 (replaces the formula test, review f7): another path fails too only when its
    /// outages cover half of the episode, summed over its episodes. All in `lan_down`.
    #[test]
    fn the_other_path_fails_too_only_over_half_of_the_episode() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert("eth0".to_string(), acc_role(100, IfaceRole::Ethernet));
        // (case, Wi-Fi episode (start, ticks), cable episodes, cause of the Wi-Fi episode)
        type Row = (&'static str, (i64, i64), &'static [(i64, i64)], Verdict);
        let rows: [Row; 5] = [
            ("a 4 s blip in a 600 s outage", (0, 600), &[(300, 4)], Verdict::WifiProblem),
            ("3 of 600 ticks", (0, 600), &[(300, 3)], Verdict::WifiProblem),
            ("3 of 4 ticks", (0, 4), &[(1, 3)], Verdict::RouterProblem),
            ("299 of 600 s", (0, 600), &[(0, 299)], Verdict::WifiProblem),
            ("two outages of 200 s cover 400 of 600 s", (0, 600), &[(0, 200), (300, 200)], Verdict::RouterProblem),
        ];
        for (case, (start, ticks), cable, want) in rows {
            let mut eps = vec![closed("wlo1", IfaceRole::Wifi, start, ticks, PathState::LanDown)];
            eps.extend(cable.iter().map(|&(s, t)| closed("eth0", IfaceRole::Ethernet, s, t, PathState::LanDown)));
            eps.sort_by_key(|e| e.start);
            let out = analyze(&eps, &view(&ifs), 1.0);
            let wifi = eps.iter().position(|e| e.iface == "wlo1").unwrap();
            assert_eq!(out[wifi].cause, want, "{case}");
            assert_eq!(out[wifi].others.is_empty(), want == Verdict::WifiProblem, "{case}");
        }
    }

    /// The cause of an episode of `role` in `state` (60 ticks, the hop known or not) without a
    /// router answer in its ticks.
    fn dec(role: IfaceRole, state: PathState, others: &[(IfaceRole, PathState)], isp_known: bool) -> Verdict {
        dec_with(role, state, others, isp_known, 0)
    }

    /// [`dec`] with the router answering in `answered` of the 60 ticks of every failing path.
    fn dec_with(role: IfaceRole, state: PathState, others: &[(IfaceRole, PathState)], isp_known: bool, answered: u32) -> Verdict {
        let mut ep = closed("wlo1", role, 0, 60, state);
        ep.flags.isp_known = isp_known;
        ep.flags.gateway = classify::GatewayEvidence { bad_ticks: 60, answered, hop_answered: answered, ..classify::GatewayEvidence::NONE };
        let others = others.iter().map(|(r, s)| VerdictPath { gateway: ep.flags.gateway, ..VerdictPath::new(*r, *s) });
        let paths: Vec<VerdictPath> = others.chain([verdict_path(&ep)]).collect();
        classify::verdict_of(&paths, isp_known)
    }

    /// Without a comparable path, only the episode's own evidence names a layer (ADR 0010):
    /// the same rule as the live verdict of one path (`classify::one_path_verdict`).
    #[test]
    fn cause_without_a_comparable_path_comes_from_the_episode_evidence() {
        use PathState::*;
        let rows = [
            // state, hop known, router answered in ticks (of 60), cause, beyond the radio
            (IspDown, true, 60, Verdict::LineProblem, true),
            (WanDown, true, 60, Verdict::InternetProblem, true),
            (WanDown, false, 60, Verdict::UpstreamProblem, true),
            (DnsDown, true, 60, Verdict::Dns, true),
            (DnsDown, true, 48, Verdict::SinglePath, true),
            (IspDown, true, 0, Verdict::SinglePath, false),
            (IspDown, true, 48, Verdict::SinglePath, false),
            (WanDown, true, 0, Verdict::SinglePath, false),
            (WanDown, true, 48, Verdict::SinglePath, false),
            (LanDown, true, 60, Verdict::SinglePath, false),
            (NoIp, true, 60, Verdict::SinglePath, false),
        ];
        for (state, known, answered, want, beyond) in rows {
            let cause = dec_with(IfaceRole::Wifi, state, &[], known, answered);
            assert_eq!(cause, want, "{state:?} {answered}/60");
            let ep = Episode { cause, one_path: true, ..episode("wlo1", IfaceRole::Wifi, 0, 60, state) };
            assert_eq!(ep.failed_beyond_radio(), beyond, "{state:?} {answered}/60");
        }
        // A cable that lost link during the episode took part: no proof (task 0299).
        let lost = [(IfaceRole::Ethernet, LinkDown)];
        assert_eq!(dec_with(IfaceRole::Wifi, WanDown, &lost, true, 60), Verdict::SinglePath);
    }

    #[test]
    fn cause_of_a_lone_failure_names_the_failing_kind_of_path() {
        let wired_ok = [(IfaceRole::Ethernet, PathState::Ok)];
        let wifi_ok = [(IfaceRole::Wifi, PathState::Ok)];
        assert_eq!(dec(IfaceRole::Wifi, PathState::LanDown, &wired_ok, true), Verdict::WifiProblem);
        assert_eq!(dec(IfaceRole::Ethernet, PathState::LanDown, &wifi_ok, true), Verdict::WiredProblem);
    }

    #[test]
    fn cause_of_a_joint_failure_comes_from_the_layer_verdict() {
        let others = [(IfaceRole::Ethernet, PathState::WanDown)];
        // The hop known, the router answered in ticks (of 60), the cause (ADR 0027).
        let rows = [
            (true, 60, Verdict::InternetProblem),
            (false, 60, Verdict::UpstreamProblem),
            (true, 48, Verdict::RouterOrBeyond),
            (false, 0, Verdict::RouterOrBeyond),
        ];
        for (known, answered, want) in rows {
            let cause = dec_with(IfaceRole::Wifi, PathState::WanDown, &others, known, answered);
            assert_eq!(cause, want, "hop known {known}, {answered}/60");
            let ep = Episode { cause, ..episode("wlo1", IfaceRole::Wifi, 0, 60, PathState::WanDown) };
            assert_eq!(ep.failed_beyond_radio(), want != Verdict::RouterOrBeyond, "hop known {known}, {answered}/60");
        }
    }

    /// `ep` with an answer of the router and of the ISP hop in each of its ticks.
    fn answered(mut ep: ClosedEp) -> ClosedEp {
        ep.flags.gateway = classify::GatewayEvidence {
            bad_ticks: ep.ticks,
            answered: ep.ticks,
            hop_answered: ep.ticks,
            ..classify::GatewayEvidence::NONE
        };
        ep
    }

    #[test]
    fn fs_a04_joint_outage_gives_a_line_problem_and_names_the_other_path() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let mut eth = answered(closed("eth0", IfaceRole::Ethernet, 10, 8, PathState::IspDown));
        eth.flags.own.self_traffic = 2;
        let eps = [answered(closed("wlo1", IfaceRole::Wifi, 10, 8, PathState::IspDown)), eth];
        let out = analyze(&eps, &view(&ifs), 1.0);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].cause, Verdict::LineProblem);
        assert_eq!(out[0].comparable, 1);
        assert_eq!(out[0].others.len(), 1);
        assert_eq!(out[0].others[0].iface, "eth0");
        assert!(out[0].others[0].self_traffic, "the flag of the other episode is passed on");
        assert!(!out[1].others[0].self_traffic);
    }

    #[test]
    fn the_cause_takes_whether_the_isp_hop_was_known_in_the_episode() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let eps =
            [("wlo1", IfaceRole::Wifi), ("eth0", IfaceRole::Ethernet)].map(|(n, r)| answered(closed(n, r, 0, 600, PathState::WanDown)));
        let mut unseen = eps.clone();
        unseen.iter_mut().for_each(|e| e.flags.isp_known = false);
        assert_eq!(analyze(&unseen, &view(&ifs), 1.0)[0].cause, Verdict::UpstreamProblem, "the hop was not known in the outage");
        assert_eq!(analyze(&eps, &view(&ifs), 1.0)[0].cause, Verdict::InternetProblem, "the hop was known in the outage");
    }

    #[test]
    fn a_path_counts_only_when_it_was_present_during_the_episode() {
        // The cable appears on day 3; the Wi-Fi drop is on day 1.
        let day = |d: i64| t0() + Duration::days(d);
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc_role(100, IfaceRole::Wifi));
        ifs.insert(
            "eth0".to_string(),
            LinkAcc { ticks: 100, role: Some(IfaceRole::Ethernet), coverage: vec![(day(2), day(3))], ..Default::default() },
        );
        let eps = [closed("wlo1", IfaceRole::Wifi, 600, 30, PathState::WanDown)];
        let out = analyze(&eps, &view(&ifs), 1.0);
        assert_eq!(out[0].cause, Verdict::SinglePath, "alone and without evidence of its own");
        assert_eq!(out[0].comparable, 0);
        // Present across the drop: a Wi-Fi problem.
        ifs.get_mut("eth0").unwrap().coverage = vec![(t0(), day(3))];
        assert_eq!(analyze(&eps, &view(&ifs), 1.0)[0].cause, Verdict::WifiProblem);
    }

    #[test]
    fn a_one_tick_blip_on_the_other_path_does_not_flip_the_cause() {
        let mut ifs = BTreeMap::new();
        ifs.insert("wlo1".to_string(), acc(100));
        ifs.insert("eth0".to_string(), acc(100));
        let eps =
            [closed("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown), closed("eth0", IfaceRole::Ethernet, 20, 1, PathState::LanDown)];
        let out = analyze(&eps, &view(&ifs), 1.0);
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
        let eps = [closed("wlo1", IfaceRole::Wifi, 10, 8, PathState::LanDown)];
        let out = analyze(&eps, &view(&ifs), 1.0);
        assert_eq!(out[0].comparable, 0);
        assert_eq!(out[0].cause, Verdict::SinglePath);
    }

    #[test]
    fn two_wifi_adapters_down_next_to_a_good_cable_are_a_wifi_problem() {
        let eps =
            [closed("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown), closed("wlo2", IfaceRole::Wifi, 10, 20, PathState::LanDown)];
        let out = analyze(&eps, &view(&three_paths()), 1.0);
        assert_eq!((out[0].cause, out[1].cause), (Verdict::WifiProblem, Verdict::WifiProblem));
        assert_eq!(out[0].comparable, 2, "the failing path and the good cable are both comparable");
        assert_eq!(out[0].others.len(), 1);
    }

    #[test]
    fn a_wifi_and_a_cable_down_next_to_a_good_wifi_are_mixed() {
        let eps =
            [closed("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown), closed("eth0", IfaceRole::Ethernet, 10, 20, PathState::IspDown)];
        let out = analyze(&eps, &view(&three_paths()), 1.0);
        assert_eq!((out[0].cause, out[1].cause), (Verdict::Mixed, Verdict::Mixed));
    }

    #[test]
    fn all_three_paths_down_at_the_router_are_a_router_problem() {
        let eps = [
            closed("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown),
            closed("wlo2", IfaceRole::Wifi, 10, 20, PathState::LanDown),
            closed("eth0", IfaceRole::Ethernet, 10, 20, PathState::LanDown),
        ];
        let out = analyze(&eps, &view(&three_paths()), 1.0);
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
            closed("wlo1", IfaceRole::Wifi, 10, 20, PathState::LanDown),
            closed("eth0", IfaceRole::Ethernet, 10, 8, PathState::LanDown),
            closed("eth0", IfaceRole::Ethernet, 20, 8, PathState::LanDown),
        ];
        let out = analyze(&eps, &view(&ifs), 1.0);
        assert_eq!(out[0].cause, Verdict::Mixed);
    }

    /// The cable lost carrier at `lost_s` (last carrier one tick before) and stays down to `back_s`.
    fn cable_lost(lost_s: i64, back_s: i64) -> BTreeMap<String, LinkAcc> {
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
        let eps = [closed("wlo1", IfaceRole::Wifi, 100, 40, PathState::LinkDown)];
        let out = analyze(&eps, &view(&cable_lost(100, 160)), 1.0);
        assert_eq!(out[0].cause, Verdict::RouterProblem);
        assert_eq!(out[0].others.len(), 1, "the cable counts as failing too for the attribution");
        assert_eq!(out[0].others[0].iface, "eth0");
        assert_eq!(out[0].comparable, 0, "it is not a fine path");
    }

    #[test]
    fn a_cable_that_failed_and_then_lost_link_is_not_left_out() {
        // Review 0300 R2: the Wi-Fi reaches the router in every tick and fails beyond it for
        // 100 s; the cable cannot reach the router for the first 60 s and then has no carrier.
        // The cable is not comparable (no link in the episode) and not "just lost link" (it
        // failed already), but it failed: the Wi-Fi is not alone and its evidence alone must not
        // blame the internet.
        let mut wifi = closed("wlo1", IfaceRole::Wifi, 100, 100, PathState::WanDown);
        wifi.flags.gateway =
            classify::GatewayEvidence { bad_ticks: 100, answered: 100, hop_answered: 100, ..classify::GatewayEvidence::NONE };
        let eps = [wifi, closed("eth0", IfaceRole::Ethernet, 100, 60, PathState::LanDown)];
        let out = analyze(&eps, &view(&cable_lost(160, 200)), 1.0);
        assert_eq!(out[0].cause, Verdict::Mixed);
        assert!(!out[0].alone);
        // Without the cable episode the Wi-Fi is alone, and its own evidence names the layer.
        let mut solo = cable_lost(160, 200);
        solo.remove("eth0");
        let out = analyze(&eps[..1], &view(&solo), 1.0);
        assert_eq!((out[0].cause, out[0].alone), (Verdict::InternetProblem, true));
    }

    #[test]
    fn a_cable_unplugged_long_before_is_not_a_witness() {
        // Same shape as the live test: the cable went down 100 s before the Wi-Fi episode.
        let eps = [closed("wlo1", IfaceRole::Wifi, 200, 20, PathState::LinkDown)];
        let out = analyze(&eps, &view(&cable_lost(100, 300)), 1.0);
        assert_eq!(out[0].cause, Verdict::SinglePath);
        assert!(out[0].others.is_empty());
    }

    #[test]
    fn a_cable_lost_three_seconds_before_the_wifi_episode_counts() {
        let eps = [closed("wlo1", IfaceRole::Wifi, 103, 20, PathState::LinkDown)];
        assert_eq!(analyze(&eps, &view(&cable_lost(100, 160)), 1.0)[0].cause, Verdict::RouterProblem);
        // 20 s before is outside the window.
        let eps = [closed("wlo1", IfaceRole::Wifi, 120, 20, PathState::LinkDown)];
        assert_eq!(analyze(&eps, &view(&cable_lost(100, 160)), 1.0)[0].cause, Verdict::SinglePath);
    }
}

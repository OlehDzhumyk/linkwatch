//! Tests of the `not_confirmed` rows (task 0599) and of the points that did not stay up (tasks 0613,
//! 0622). `not_measured_tests` feeds ticks to the analyzer; here the times are made by hand.
//! Synthetic data only.
use super::*;
use crate::analyze::attribution::Attribution;
use crate::analyze::{BandStats, IfaceReport, Report, TrustLevel};
use crate::compare::compare;
use crate::model::{IfaceRole, IncidentOrigin, PathState, Verdict};

fn t(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000 + s, 0).unwrap()
}

fn drop_of((from, to): (i64, i64)) -> Episode {
    Episode {
        iface: "wlo1".into(),
        role: IfaceRole::Wifi,
        start: t(from),
        end: t(to),
        duration_s: (to - from) as f64,
        ticks: (to - from) as u32,
        state: PathState::LanDown,
        onset_state: PathState::LanDown,
        cause: Verdict::SinglePath,
        origin: IncidentOrigin::Network,
        band: None,
        speedtest_active: false,
        context: vec![],
        context_msg: vec![],
        finding: crate::analyze::attribution::Finding::network(),
        one_path: false,
        part_proven: false,
    }
}

/// A point that measured from 0 s to 7200 s, with outages at `drops` (from, to).
fn point(label: &str, level: TrustLevel, drops: &[(i64, i64)]) -> SessionResult {
    let path = IfaceReport { iface: "wlo1".into(), role: Some(IfaceRole::Wifi), ticks: 7200, availability_pct: 99.0, ..Default::default() };
    let mut report = Report { from: Some(t(0)), to: Some(t(7200)), hours: 2.0, ifaces: vec![path], ..Default::default() };
    report.observer_trust.level = level;
    report.episodes = drops.iter().copied().map(drop_of).collect();
    SessionResult {
        id: label.into(),
        label: label.into(),
        meta: None,
        network: Default::default(),
        clock_synced: Some(true),
        clock_jumps: 0,
        gaps: vec![],
        report,
    }
}

fn names(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|l| l.to_string()).collect()
}

/// From, to, points that stayed up.
type Row = (i64, i64, &'static [&'static str]);

/// Case, outage of `p`, failures of `a`, the not_confirmed rows.
type Case = (&'static str, (i64, i64), &'static [(i64, i64)], &'static [Row]);

/// The polluted point `p` failed once; the clean point `c` stayed up; the clean point `a` failed at
/// `clean`. The tolerance is 2 s, so a clean failure hides 2 s on each side of it.
#[test]
fn a_short_edge_of_a_polluted_outage_beside_a_clean_failure_is_no_row() {
    let cases: [Case; 9] = [
        ("no clean failure", (2395, 2425), &[], &[(2395, 2425, &["a", "c"])]),
        ("a short outage that no clean failure cut", (2395, 2398), &[], &[(2395, 2398, &["a", "c"])]),
        ("one short edge", (2395, 2425), &[(2400, 2425)], &[]),
        ("two short edges", (2395, 2415), &[(2400, 2410)], &[]),
        ("two short edges 30 minutes apart", (2395, 4202), &[(2400, 4195)], &[]),
        ("short, then long", (2395, 4200), &[(2400, 2410)], &[(2412, 4200, &["a", "c"])]),
        ("long, then short", (600, 2415), &[(2400, 2410)], &[(600, 2398, &["a", "c"])]),
        // 9 s is short, 10 s is an outage of its own.
        ("long, 9 s, long", (600, 4200), &[(2000, 2010), (2023, 2033)], &[(600, 1998, &["a", "c"]), (2035, 4200, &["a", "c"])]),
        (
            "long, 10 s, long",
            (600, 4200),
            &[(2000, 2010), (2024, 2034)],
            &[(600, 1998, &["a", "c"]), (2012, 2022, &["a", "c"]), (2036, 4200, &["a", "c"])],
        ),
    ];
    for (case, polluted, clean, want) in cases {
        let points =
            vec![point("a", TrustLevel::Clean, clean), point("c", TrustLevel::Clean, &[]), point("p", TrustLevel::Polluted, &[polluted])];
        let rep = compare(points, &CompareOpts::default());
        let rows: Vec<_> = rep.correlated.iter().filter(|c| c.kind == CorrelatedKind::NotConfirmed).collect();
        assert_eq!(rows.len(), want.len(), "{case}: {rows:#?}");
        for (row, (from, to, up)) in rows.iter().zip(want) {
            assert_eq!((row.start, row.end), (t(*from), t(*to)), "{case}");
            assert_eq!((&row.affected[..], &row.unaffected[..]), (&["p".to_string()][..], &names(up)[..]), "{case}");
        }
        let note = rep.findings_msg.iter().find(|m| m.code == "cf_polluted").expect(case);
        assert_eq!(note.args["n"], want.len().to_string(), "{case}: the count is the rows");
        // The failures of the clean point keep their own rows.
        assert_eq!(rep.correlated.len() - rows.len(), clean.len(), "{case}");
    }
}

/// Case, outages of `p1`, outages of `p2`, failure of `a`, the row (from, to, points), the count of `p1`.
type OwnCase = (&'static str, &'static [(i64, i64)], &'static [(i64, i64)], (i64, i64), Option<(i64, i64, &'static [&'static str])>, u32);

/// Review 0599 r2 g4: a short outage that ended before the clean failure is no edge of the next one,
/// also when the tolerance joins the two.
#[test]
fn a_short_outage_of_its_own_beside_a_clean_failure_stays_a_row() {
    let cases: [OwnCase; 6] = [
        ("two polluted points", &[(2391, 2396)], &[(2397, 2425)], (2400, 2425), Some((2391, 2398, &["p1", "p2"])), 1),
        ("one polluted point", &[(2390, 2395), (2396, 2425)], &[], (2400, 2425), Some((2390, 2398, &["p1"])), 1),
        ("after the clean failure", &[(2400, 2428), (2430, 2434)], &[], (2400, 2425), Some((2427, 2434, &["p1"])), 1),
        ("up to the tolerance", &[(2391, 2398), (2399, 2425)], &[], (2400, 2425), Some((2391, 2398, &["p1"])), 1),
        // Both outages go on into the clean failure: only edges are left.
        ("two edges", &[(2391, 2425)], &[(2393, 2425)], (2400, 2425), None, 0),
        ("the first outage reaches the clean failure", &[(2391, 2399)], &[(2400, 2425)], (2400, 2425), None, 0),
    ];
    for (case, p1, p2, clean, want, count) in cases {
        let points = vec![
            point("a", TrustLevel::Clean, &[clean]),
            point("c", TrustLevel::Clean, &[]),
            point("p1", TrustLevel::Polluted, p1),
            point("p2", TrustLevel::Polluted, p2),
        ];
        let rep = compare(points, &CompareOpts::default());
        let rows: Vec<_> = rep.correlated.iter().filter(|c| c.kind == CorrelatedKind::NotConfirmed).collect();
        let got: Vec<_> = rows.iter().map(|r| (r.start, r.end, r.affected.clone())).collect();
        let want: Vec<_> = want.iter().map(|(from, to, who)| (t(*from), t(*to), names(who))).collect();
        assert_eq!(got, want, "{case}");
        let note = rep.findings_msg.iter().find(|m| m.code == "cf_polluted" && m.args["label"] == "p1").expect(case);
        assert_eq!(note.args["n"], count.to_string(), "{case}: the count of p1");
    }
}

/// What a point did, from and to in seconds.
#[derive(Debug, Clone, Copy)]
enum Did<'a> {
    /// A network-caused outage of the path.
    Net(i64, i64),
    /// The same, with this layer verdict.
    Named(Verdict, i64, i64),
    /// An outage with an unclear cause (`inconclusive`: for example a busy channel).
    Unclear(i64, i64),
    /// An outage that the measuring host explains.
    Host(i64, i64),
    /// A short outage under our own speed test.
    Load(i64, i64),
    /// The session ended at this second.
    Ends(i64),
    /// The monitor recorded nothing.
    Gap(i64, i64),
    /// The path had no measurement: no link, no probe result, or no sample.
    Blank(i64, i64),
    /// The path is a cable.
    Cable,
    /// A second path with this role, and what it did.
    Beside(IfaceRole, &'a [Did<'a>]),
    /// A second path with this role that never had a link.
    NeverBeside(IfaceRole),
    /// The band of the path.
    Band(&'static str),
    /// The observer is polluted.
    Dirty,
    /// The observer has a tick each this number of seconds.
    Every(i64),
}

/// The outage that `did` describes, on the path of [`drop_of`].
fn outage(did: Did) -> Option<Episode> {
    let ep = match did {
        Did::Net(from, to) => drop_of((from, to)),
        Did::Named(cause, from, to) => Episode { cause, ..drop_of((from, to)) },
        Did::Unclear(from, to) => {
            let mut ep = drop_of((from, to));
            ep.finding.attribution = Attribution::Inconclusive;
            ep
        }
        Did::Host(from, to) => Episode { origin: IncidentOrigin::Observer, ..drop_of((from, to)) },
        Did::Load(from, to) => Episode { speedtest_active: true, ..drop_of((from, to)) },
        _ => return None,
    };
    Some(ep)
}

/// The times without a measurement of a path that did this.
fn blanks(did: &[Did]) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    did.iter().filter_map(|d| if let Did::Blank(from, to) = *d { Some((t(from), t(to))) } else { None }).collect()
}

fn point_that(label: &str, did: &[Did]) -> SessionResult {
    let mut s = point(label, TrustLevel::Clean, &[]);
    s.report.episodes = did.iter().filter_map(|d| outage(*d)).collect();
    s.report.ifaces[0].not_measured = blanks(did);
    for d in did {
        match *d {
            Did::Ends(at) => s.report.to = Some(t(at)),
            Did::Gap(from, to) => s.gaps.push((t(from), t(to))),
            Did::Cable => s.report.ifaces[0].role = Some(IfaceRole::Ethernet),
            Did::Band(band) => s.report.ifaces[0].bands = vec![BandStats { band: band.into(), ticks: 7200, ..Default::default() }],
            Did::Dirty => s.report.observer_trust.level = TrustLevel::Polluted,
            Did::Every(tick_s) => s.report.tick_s = tick_s as f64,
            _ => {}
        }
    }
    let path = &s.report.ifaces[0];
    let (role, band) = (path.role.unwrap(), path.bands.first().map(|b| b.band.clone()));
    for ep in &mut s.report.episodes {
        (ep.role, ep.band) = (role, band.clone());
    }
    for d in did {
        match *d {
            Did::Beside(role, did) => add_path(&mut s, role, did),
            Did::NeverBeside(role) => {
                let whole = s.report.from.zip(s.report.to).unwrap();
                let path = IfaceReport { ticks: 0, not_measured: vec![whole], ..next_path(&s, role) };
                s.report.ifaces.push(path);
            }
            _ => {}
        }
    }
    s
}

/// The next path of `s`: "path2", then "path3".
fn next_path(s: &SessionResult, role: IfaceRole) -> IfaceReport {
    let iface = format!("path{}", s.report.ifaces.len() + 1);
    IfaceReport { iface, role: Some(role), ticks: 7200, availability_pct: 99.0, ..Default::default() }
}

/// Adds a path that did this. Each outage of the point gets a layer verdict: every other path failed
/// at that time too, or it was fine. Any overlap is enough here; `analyze` needs at least
/// `CROSS_PATH_OVERLAP_SHARE` of the outage, so use outages of two paths that overlap for half or more,
/// or that do not overlap, where the verdict decides the kind (`wifi_problem`). A path without a
/// measurement in the outage is in no verdict, as in `analyze`.
fn add_path(s: &mut SessionResult, role: IfaceRole, did: &[Did]) {
    let path = IfaceReport { not_measured: blanks(did), ..next_path(s, role) };
    let outages = did.iter().filter_map(|d| outage(*d));
    s.report.episodes.extend(outages.map(|ep| Episode { iface: path.iface.clone(), role, ..ep }));
    s.report.ifaces.push(path);
    let all = s.report.episodes.clone();
    for ep in &mut s.report.episodes {
        let failed = |iface: &str| all.iter().any(|o| o.iface == iface && o.start < ep.end && ep.start < o.end);
        let state = |path: &IfaceReport| (path.role.unwrap(), if failed(&path.iface) { PathState::LanDown } else { PathState::Ok });
        let compared = |path: &&IfaceReport| !path.not_measured.iter().any(|&(from, to)| from < ep.end && ep.start < to);
        let states: Vec<_> = s.report.ifaces.iter().filter(compared).map(state).collect();
        ep.cause = crate::classify::verdict(&states, true);
    }
    s.report.episodes.sort_by(Episode::time_order);
}

/// Kind, points that failed, points that stayed up.
type Incident = (CorrelatedKind, &'static [&'static str], &'static [&'static str]);

/// Case, the points a, b, c (what each did), the incidents.
type UpCase = (&'static str, &'static [&'static [Did<'static>]], &'static [Incident]);

/// The incidents of the points `a`, `b`, `c`, in this order of the sessions or in the reverse one.
/// The names are sorted: only their order may follow the sessions.
fn incidents(did: &[&[Did]], reverse: bool) -> Vec<(CorrelatedKind, Vec<String>, Vec<String>)> {
    let mut points: Vec<_> = ["a", "b", "c"].iter().zip(did).map(|(label, did)| point_that(label, did)).collect();
    if reverse {
        points.reverse();
    }
    let sorted = |mut labels: Vec<String>| {
        labels.sort();
        labels
    };
    let rep = compare(points, &CompareOpts::default());
    rep.correlated.into_iter().map(|c| (c.kind, sorted(c.affected), sorted(c.unaffected))).collect()
}

/// Checks every case and names all that fail, so a red run shows each red row.
fn check_up_cases(cases: &[UpCase]) {
    let mut wrong = Vec::new();
    for (case, did, want) in cases {
        let want: Vec<_> = want.iter().map(|(kind, failed, up)| (kind.clone(), names(failed), names(up))).collect();
        for reverse in [false, true] {
            let got = incidents(did, reverse);
            if got != want {
                wrong.push(format!("{case} (reverse order: {reverse}): got {got:?}, want {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Task 0613: a point whose own outage has no network cause did not stay up for that time. It is no
/// proof of a working network, so it takes no part in the incident.
#[test]
fn a_point_that_failed_with_another_cause_did_not_stay_up() {
    use CorrelatedKind::{LocalOnly, SharedOutage, WifiOnlyOutage};
    use Did::*;
    check_up_cases(&[
        ("unclear for all of it", &[&[Net(600, 620)], &[Unclear(600, 620)]], &[]),
        ("a fault of the host", &[&[Net(600, 620)], &[Host(600, 620)]], &[]),
        ("under our own speed test", &[&[Net(600, 620)], &[Load(600, 620)]], &[]),
        ("unclear for half of it", &[&[Net(600, 620)], &[Unclear(600, 610)]], &[]),
        ("the clocks differ by the tolerance", &[&[Net(600, 620)], &[Unclear(602, 622)]], &[]),
        ("a short outage, the clocks differ", &[&[Net(600, 603)], &[Unclear(602, 605)]], &[]),
        ("one unclear outage beside two failures", &[&[Net(600, 610), Net(630, 640)], &[Unclear(600, 640)]], &[]),
        ("the second failure only", &[&[Net(600, 610), Net(630, 650)], &[Unclear(600, 612)]], &[(LocalOnly, &["a"], &["b"])]),
        ("two outages of b in one failure", &[&[Net(600, 640)], &[Unclear(600, 612), Host(618, 640)]], &[]),
        ("the session ended in the outage", &[&[Net(600, 620)], &[Ends(605)]], &[]),
        ("a DNS failure", &[&[Named(Verdict::Dns, 600, 620)], &[Unclear(600, 620)]], &[]),
        ("the cable failed with its host", &[&[Named(Verdict::WifiProblem, 600, 620)], &[Cable, Host(600, 620)]], &[]),
        ("only a polluted point failed", &[&[Dirty, Net(600, 620)], &[Unclear(600, 620)]], &[]),
        ("c is still proof", &[&[Net(600, 620)], &[Unclear(600, 620)], &[]], &[(LocalOnly, &["a"], &["c"])]),
        ("two failed", &[&[Net(600, 620)], &[Unclear(600, 620)], &[Net(600, 620)]], &[(SharedOutage, &["a", "c"], &[])]),
        (
            "the other band is no proof",
            &[&[Band("5 GHz"), Net(600, 620)], &[Band("2.4 GHz"), Unclear(600, 620)], &[Band("5 GHz"), Net(600, 620)]],
            &[(SharedOutage, &["a", "c"], &[])],
        ),
        (
            "the own cable of a stayed up, the cable b did not",
            &[&[Named(Verdict::WifiProblem, 600, 620)], &[Cable, Host(600, 620)], &[Net(600, 620)]],
            &[(WifiOnlyOutage, &["a", "c"], &[])],
        ),
    ]);
}

/// The limits of the rule of task 0613: what it must not change.
#[test]
fn a_point_that_stayed_up_for_nearly_all_of_the_outage_is_still_proof() {
    use CorrelatedKind::{BandSpecific, LocalOnly, PartialOverlap, SharedOutage};
    use Did::*;
    check_up_cases(&[
        ("up all the time", &[&[Net(600, 620)], &[]], &[(LocalOnly, &["a"], &["b"])]),
        ("5 s unclear in 2 hours", &[&[Net(0, 7200)], &[Unclear(3000, 3005)]], &[(LocalOnly, &["a"], &["b"])]),
        ("unclear long before and after", &[&[Net(600, 620)], &[Unclear(500, 590), Host(630, 700)]], &[(LocalOnly, &["a"], &["b"])]),
        // 40 s: 4 s are lost with the tolerance of 2 s on one side, 36 s are proven (the limit, 90 %).
        ("proven for 90 %", &[&[Net(600, 640)], &[Unclear(590, 602)]], &[(LocalOnly, &["a"], &["b"])]),
        ("unclear beside a network fault", &[&[Net(600, 620)], &[Net(600, 605), Unclear(608, 620)]], &[(SharedOutage, &["a", "b"], &[])]),
        ("two network causes", &[&[Net(600, 620)], &[Net(601, 621)]], &[(SharedOutage, &["a", "b"], &[])]),
        ("a gap", &[&[Net(600, 620)], &[Gap(605, 610)]], &[]),
        ("unclear and polluted", &[&[Net(600, 620)], &[Dirty, Unclear(600, 620)]], &[]),
        ("a DNS failure beside a point that was up", &[&[Named(Verdict::Dns, 600, 620)], &[]], &[(PartialOverlap, &["a"], &["b"])]),
        (
            "the other band stayed up",
            &[&[Band("5 GHz"), Net(600, 620)], &[Band("2.4 GHz")], &[Band("5 GHz"), Net(600, 620)]],
            &[(BandSpecific, &["a", "c"], &["b"])],
        ),
    ]);
}

/// Review 0613 r1 f1: `b` was up for a real part of the outage, but for less than the proof of
/// "stayed up". It proves that the router and the line worked, so the outage is not shared.
#[test]
fn a_point_that_was_up_for_a_part_makes_no_outage_shared() {
    use CorrelatedKind::{LocalOnly, PartialOverlap, SharedOutage, WifiOnlyOutage};
    use Did::*;
    const FAILED: &[Did] = &[Net(600, 620)];
    const LONG: &[Did] = &[Net(600, 800)];
    const FIVE_GHZ: &[Did] = &[Band("5 GHz"), Net(600, 620)];
    const OWN_CABLE_UP: &[Did] = &[Named(Verdict::WifiProblem, 600, 620)];
    const PARTIAL: &[Incident] = &[(PartialOverlap, &["a", "c"], &[])];
    const SHARED: &[Incident] = &[(SharedOutage, &["a", "c"], &[])];
    const WIFI_ONLY: &[Incident] = &[(WifiOnlyOutage, &["a", "c"], &[])];
    check_up_cases(&[
        // The sequence of the review: 1 s of 20 s costs 1 s, so the cable stayed up.
        ("a host blip of 1 s on a cable", &[FAILED, &[Cable, Host(610, 611)], FAILED], &[(PartialOverlap, &["a", "c"], &["b"])]),
        ("up until 80 %, then unclear", &[FAILED, &[Unclear(616, 640)], FAILED], PARTIAL),
        ("the session ended at 80 %", &[FAILED, &[Ends(616)], FAILED], PARTIAL),
        ("up for 80 % outside a gap", &[FAILED, &[Gap(608, 612)], FAILED], PARTIAL),
        ("the other band was up for 80 %", &[FIVE_GHZ, &[Band("2.4 GHz"), Unclear(608, 612)], FIVE_GHZ], PARTIAL),
        // The floor: 10 % of 200 s is 20 s. With the tolerance, 777 s leaves 21 s and 778 s leaves 20 s.
        ("up for 10.5 %", &[LONG, &[Unclear(580, 777)], LONG], PARTIAL),
        ("up for 10 %", &[LONG, &[Unclear(580, 778)], LONG], SHARED),
        ("a gap for all of it", &[FAILED, &[Gap(590, 630)], FAILED], SHARED),
        ("polluted, up for 80 %", &[FAILED, &[Dirty, Unclear(608, 612)], FAILED], SHARED),
        // The own cable of `a` is the proof of a Wi-Fi-only outage. The cable `b` agrees with it. The
        // Wi-Fi of `b` denies it: the radio of the router worked for `b`.
        ("Wi-Fi only, the cable b up for 80 %", &[OWN_CABLE_UP, &[Cable, Host(608, 612)], FAILED], WIFI_ONLY),
        ("Wi-Fi only, the Wi-Fi of b up for 80 %", &[OWN_CABLE_UP, &[Host(608, 612)], FAILED], PARTIAL),
        // One failed point beside a part of proof stays no incident; a full proof counts alone.
        ("one failed", &[FAILED, &[Unclear(608, 612)]], &[]),
        ("one failed, c stayed up", &[FAILED, &[Unclear(608, 612)], &[]], &[(LocalOnly, &["a"], &["c"])]),
        // Two outages of b at the same time count once: 2 s of 20 s, so b stayed up.
        ("two paths at the same time", &[FAILED, &[Host(609, 611), Unclear(609, 611)]], &[(LocalOnly, &["a"], &["b"])]),
    ]);
}

/// Review 0613 r1 f1: what the reader sees. The point that was up for a part counts as active.
#[test]
fn a_point_that_was_up_for_a_part_counts_as_active() {
    use Did::*;
    let net = Net(600, 620);
    let cases: [(Did, &[Did], &str, &[&str]); 3] = [
        (net, &[Unclear(608, 612)], "2 of 3 active observers failed", &[]),
        (Named(Verdict::WifiProblem, 600, 620), &[Cable, Host(608, 612)], "all 2 active Wi-Fi observers failed", &["cf_wifi_only"]),
        (net, &[Unclear(600, 620)], "all 2 active observers failed", &["cf_shared"]),
    ];
    for (a, b, detail, findings) in cases {
        let points = vec![point_that("a", &[a]), point_that("b", b), point_that("c", &[net])];
        let rep = compare(points, &CompareOpts::default());
        assert_eq!(rep.correlated.len(), 1, "{detail}");
        assert!(rep.correlated[0].detail.starts_with(detail), "want {detail}: {}", rep.correlated[0].detail);
        let said: Vec<_> = rep.findings_msg.iter().map(|m| m.code.as_str()).filter(|c| ["cf_shared", "cf_wifi_only"].contains(c)).collect();
        assert_eq!(said, findings, "{detail}");
    }
}

/// Review 0613 r2 f1: each path of a point is proof of its own. One path that was down for all of the
/// outage does not hide the other path that was up.
#[test]
fn a_path_that_was_up_counts_beside_a_path_of_the_same_point_that_was_down() {
    use CorrelatedKind::{LocalOnly, PartialOverlap, SharedOutage, WifiOnlyOutage};
    use Did::*;
    use IfaceRole::{Ethernet, Wifi};
    const FAILED: &[Did] = &[Net(600, 620)];
    const OWN_CABLE_UP: &[Did] = &[Named(Verdict::WifiProblem, 600, 620)];
    const PARTIAL: &[Incident] = &[(PartialOverlap, &["a", "c"], &[])];
    const SHARED: &[Incident] = &[(SharedOutage, &["a", "c"], &[])];
    const WIFI_ONLY: &[Incident] = &[(WifiOnlyOutage, &["a", "c"], &[])];
    check_up_cases(&[
        // The sequence of the review: the USB adapter of the cable reset, the Wi-Fi was up.
        ("the cable down, the Wi-Fi up", &[FAILED, &[Beside(Ethernet, &[Host(600, 620)])], FAILED], PARTIAL),
        ("the Wi-Fi down, the cable up", &[FAILED, &[Host(600, 620), Beside(Ethernet, &[])], FAILED], PARTIAL),
        ("both paths down", &[FAILED, &[Host(600, 620), Beside(Ethernet, &[Host(600, 620)])], FAILED], SHARED),
        ("one after the other", &[FAILED, &[Unclear(600, 610), Beside(Ethernet, &[Host(608, 620)])], FAILED], PARTIAL),
        ("the cable had no link", &[FAILED, &[Unclear(600, 620), Beside(Ethernet, &[Blank(600, 620)])], FAILED], SHARED),
        ("the monitor recorded nothing", &[FAILED, &[Gap(590, 630), Beside(Ethernet, &[Host(600, 620)])], FAILED], SHARED),
        // Only a Wi-Fi path that was up itself denies the radio fault that the cable of `a` proves.
        ("Wi-Fi only, the Wi-Fi of b up", &[OWN_CABLE_UP, &[Beside(Ethernet, &[Host(600, 620)])], FAILED], PARTIAL),
        ("Wi-Fi only, the cable of b up", &[OWN_CABLE_UP, &[Host(600, 620), Beside(Ethernet, &[])], FAILED], WIFI_ONLY),
        ("a third path up", &[FAILED, &[Host(600, 620), Beside(Ethernet, &[Host(600, 620)]), Beside(Ethernet, &[])], FAILED], PARTIAL),
        ("two Wi-Fi paths, one up", &[FAILED, &[Host(600, 620), Beside(Wifi, &[])], FAILED], PARTIAL),
        // A full witness needs every path (task 0613): one failed point alone makes no incident.
        ("one failed", &[FAILED, &[Beside(Ethernet, &[Host(600, 620)])]], &[]),
        ("one failed, c stayed up", &[FAILED, &[Beside(Ethernet, &[Host(600, 620)])], &[]], &[(LocalOnly, &["a"], &["c"])]),
    ]);
}

/// Task 0622: a path proves nothing for the time in which it has no measurement, whatever the cause: a
/// hole in the recording, a tick without a result, or no link. Two points can also have the same hole.
#[test]
fn a_path_without_a_measurement_is_no_proof_for_that_time() {
    use CorrelatedKind::{LocalOnly, PartialOverlap, SharedOutage, WifiOnlyOutage};
    use Did::*;
    use IfaceRole::{Ethernet, Wifi};
    const FAILED: &[Did] = &[Net(600, 620)];
    const SHORT: &[Did] = &[Net(600, 610)];
    const LONG: &[Did] = &[Net(600, 1200)];
    const LOCAL: &[Incident] = &[(LocalOnly, &["a"], &["b"])];
    const PARTIAL: &[Incident] = &[(PartialOverlap, &["a", "c"], &[])];
    const SHARED: &[Incident] = &[(SharedOutage, &["a", "c"], &[])];
    check_up_cases(&[
        // The two sequences of the task: an outage of 10 s.
        ("a hole of 10 s", &[SHORT, &[Blank(600, 610)]], &[]),
        ("the cable out, the Wi-Fi active", &[SHORT, &[Beside(Ethernet, &[Blank(600, 610)])]], &[]),
        ("the cable out all day, the Wi-Fi active", &[SHORT, &[Beside(Ethernet, &[Blank(100, 7200)])]], &[]),
        ("the cable out, the Wi-Fi active, two failed", &[SHORT, &[Beside(Ethernet, &[Blank(600, 610)])], SHORT], PARTIAL),
        ("a hole of 10 s, two failed", &[SHORT, &[Blank(600, 610)], SHORT], SHARED),
        ("the cable out, c stayed up", &[SHORT, &[Beside(Ethernet, &[Blank(600, 610)])], &[]], &[(LocalOnly, &["a"], &["c"])]),
        ("1 s without a result in 20 s", &[FAILED, &[Blank(609, 610)]], LOCAL),
        ("3 s without a result in 20 s", &[FAILED, &[Blank(609, 612)]], &[]),
        // Review 0613 r3 f2: the cable had an outage of 2 s, then no link for 18 s.
        (
            "a short outage, then no link",
            &[FAILED, &[Unclear(600, 620), Beside(Ethernet, &[Host(600, 602), Blank(602, 620)])], FAILED],
            SHARED,
        ),
        // Review 0613 r3 f3: one tick without a link does not hide the other 10 minutes of the cable.
        ("one tick without a link in 10 minutes", &[LONG, &[Unclear(600, 1200), Beside(Ethernet, &[Blank(900, 901)])], LONG], PARTIAL),
        // The Wi-Fi of b without a link does not deny the radio fault that the cable of a proves.
        (
            "Wi-Fi only, the Wi-Fi of b had no link",
            &[&[Named(Verdict::WifiProblem, 600, 620)], &[Cable, Beside(Wifi, &[Blank(600, 620)])], FAILED],
            &[(WifiOnlyOutage, &["a", "c"], &[])],
        ),
        // The clock tolerance of 2 s moves a hole; the hole is not longer for it.
        ("a hole that ends 2 s before", &[FAILED, &[Blank(590, 598)]], LOCAL),
        ("a hole that ends 1 s after the start", &[FAILED, &[Blank(590, 601)]], &[]),
        ("a hole that starts 2 s after", &[FAILED, &[Blank(622, 640)]], LOCAL),
        // Both points restart at 600 s. The outage that follows is one of a only.
        ("both restart, then a fails", &[&[Blank(600, 604), Net(604, 624)], &[Blank(600, 604)]], LOCAL),
        ("both restart, a fails at once", &[&[Net(600, 604)], &[Blank(600, 604)]], &[]),
        ("a cable that never had a link", &[FAILED, &[NeverBeside(Ethernet)]], LOCAL),
    ]);
}

/// Review 0622 r1 f3: a point with slow ticks can have no tick in a short outage. Only a time of at
/// least one tick surely has one, wherever the ticks and the clocks are.
#[test]
fn a_point_without_a_tick_in_the_outage_is_no_proof() {
    use CorrelatedKind::{LocalOnly, PartialOverlap, SharedOutage};
    use Did::*;
    const SHORT: &[Did] = &[Every(1), Net(601, 604)];
    const FIVE: &[Did] = &[Every(1), Net(600, 605)];
    const LONG: &[Did] = &[Every(1), Net(600, 620)];
    const LOCAL: &[Incident] = &[(LocalOnly, &["a"], &["b"])];
    check_up_cases(&[
        ("3 s, a tick each 5 s", &[SHORT, &[Every(5)]], &[]),
        ("3 s, a tick each 3 s", &[SHORT, &[Every(3)]], LOCAL),
        ("5 s, a tick each 5 s", &[FIVE, &[Every(5)]], LOCAL),
        ("one tick each", &[&[Every(1), Net(600, 601)], &[Every(1)]], LOCAL),
        ("3 s, two failed", &[SHORT, &[Every(5)], SHORT], &[(SharedOutage, &["a", "c"], &[])]),
        ("5 s, two failed", &[FIVE, &[Every(5)], FIVE], &[(PartialOverlap, &["a", "c"], &["b"])]),
        // A part of proof: 5 s of 20 s, with a tick each 5 s and each 6 s.
        ("up for 5 s, a tick each 5 s", &[LONG, &[Every(5), Unclear(600, 615)], LONG], &[(PartialOverlap, &["a", "c"], &[])]),
        ("up for 5 s, a tick each 6 s", &[LONG, &[Every(6), Unclear(600, 615)], LONG], &[(SharedOutage, &["a", "c"], &[])]),
    ]);
}

/// Task 0622 (review 0613 r2 f4, review 0622 r1 f5): the detail of a local or band failure says that a
/// third point was up only for a part, or proved nothing. Then the text does not say "only a failed".
#[test]
fn the_detail_names_a_third_point_that_is_no_full_proof() {
    use Did::*;
    const A: &[Did] = &[Band("5 GHz"), Net(600, 620)];
    const OTHER_BAND: &[Did] = &[Band("2.4 GHz")];
    const PART: &[Did] = &[Unclear(608, 612)];
    const NONE: &[Did] = &[Unclear(600, 620)];
    const PART_NOTE: &str = "; 1 other observer(s) proven up only for a part of that time";
    const NONE_NOTE: &str = "; 1 other observer(s) with no proof for that time";
    let cases: [(&[&[Did]], String); 8] = [
        (&[A, OTHER_BAND], "only a failed while 1 other observer(s) stayed online (local Wi-Fi)".into()),
        (&[A, OTHER_BAND, NONE], format!("a failed while 1 other observer(s) stayed online (local Wi-Fi){NONE_NOTE}")),
        (&[A, OTHER_BAND, PART, NONE], format!("a failed while 1 other observer(s) stayed online (local Wi-Fi){PART_NOTE}{NONE_NOTE}")),
        // A polluted point is in no text (rule M15).
        (&[A, OTHER_BAND, &[Dirty]], "only a failed while 1 other observer(s) stayed online (local Wi-Fi)".into()),
        (&[A, OTHER_BAND, PART], format!("a failed while 1 other observer(s) stayed online (local Wi-Fi){PART_NOTE}")),
        (&[A, OTHER_BAND, A], "only 5 GHz observers failed while other band(s) stayed online".into()),
        (&[A, OTHER_BAND, A, PART], format!("5 GHz observers failed while other band(s) stayed online{PART_NOTE}")),
        (&[A, OTHER_BAND, A, NONE], format!("5 GHz observers failed while other band(s) stayed online{NONE_NOTE}")),
    ];
    for (did, want) in cases {
        let points = ["a", "b", "c", "d"].iter().zip(did).map(|(label, did)| point_that(label, did)).collect();
        let details: Vec<_> = compare(points, &CompareOpts::default()).correlated.into_iter().map(|c| c.detail).collect();
        assert_eq!(details, [want], "{did:?}");
    }
}

/// Review 0613 r2 f2: the span of two failed points contains the difference of their clocks. It is no
/// time in which a third point with the same outage was up.
#[test]
fn a_clock_difference_is_no_time_in_which_a_point_was_up() {
    use CorrelatedKind::{PartialOverlap, SharedOutage};
    use Did::*;
    const SHARED: &[Incident] = &[(SharedOutage, &["a", "c"], &[])];
    const PARTIAL: &[Incident] = &[(PartialOverlap, &["a", "c"], &[])];
    check_up_cases(&[
        ("3 s, the clock of c is 1 s ahead", &[&[Net(600, 603)], &[Unclear(600, 603)], &[Net(601, 604)]], SHARED),
        ("8 s, three clocks", &[&[Net(600, 608)], &[Unclear(601, 609)], &[Net(602, 610)]], SHARED),
        ("3 s, the clocks differ by the tolerance", &[&[Net(600, 603)], &[Unclear(600, 603)], &[Net(602, 605)]], SHARED),
        // Up for more than two tolerances (4 s), or for half of a short outage: no clock explains it.
        ("up for 4 s of 20 s", &[&[Net(600, 620)], &[Unclear(600, 616)], &[Net(600, 620)]], SHARED),
        ("up for 5 s of 20 s", &[&[Net(600, 620)], &[Unclear(600, 615)], &[Net(600, 620)]], PARTIAL),
        ("1 s of 3 s", &[&[Net(600, 603)], &[Host(601, 602)], &[Net(600, 603)]], PARTIAL),
        ("3 s, b up for all of it", &[&[Net(600, 603)], &[], &[Net(600, 603)]], &[(PartialOverlap, &["a", "c"], &["b"])]),
    ]);
}

/// What the reader gets for the outage of `a` (and `c`) beside `b`: the detail, short, and whether `b`
/// is listed as up.
fn outcome(failed: &[&str], net: Did, b: &[Did]) -> String {
    let mut points: Vec<_> = failed.iter().map(|label| point_that(label, &[net, Did::Ends(9000)])).collect();
    points.insert(1, point_that("b", b));
    let rep = compare(points, &CompareOpts::default());
    let row = |c: &CorrelatedIncident| {
        let kind = match c.kind {
            CorrelatedKind::SharedOutage => "shared",
            CorrelatedKind::PartialOverlap => "partial",
            CorrelatedKind::LocalOnly => "local",
            _ => "other",
        };
        if c.unaffected.is_empty() { kind.to_string() } else { format!("{kind}, {} up", c.unaffected.join(" ")) }
    };
    if rep.correlated.is_empty() { "-".into() } else { rep.correlated.iter().map(row).collect::<Vec<_>>().join("; ") }
}

/// Review 0613 r2: every combination of the paths of `b`, the time in which it was unclear and the
/// length of the outage. "start" and "end" are half of the outage, in whole seconds rounded up.
#[test]
fn every_combination_of_paths_unclear_time_and_length() {
    let mut got = String::new();
    for paths in ["Wi-Fi", "Wi-Fi unclear, cable up", "Wi-Fi and cable unclear"] {
        for length in [3, 20, 7200] {
            let (from, to, half) = (600, 600 + length, (length + 1) / 2);
            let middle = from + length / 2;
            let times = [
                ("none", None),
                ("inner 1 s", Some((middle, middle + 1))),
                ("start", Some((from, from + half))),
                ("end", Some((to - half, to))),
                ("all", Some((from, to))),
            ];
            for (when, unclear) in times {
                let own: Vec<Did> = unclear.iter().map(|&(from, to)| Did::Unclear(from, to)).collect();
                let mut b = [&own[..], &[Did::Ends(9000)]].concat();
                match paths {
                    "Wi-Fi" => {}
                    "Wi-Fi unclear, cable up" => b.push(Did::Beside(IfaceRole::Ethernet, &[])),
                    _ => b.push(Did::Beside(IfaceRole::Ethernet, &own)),
                }
                let net = Did::Net(from, to);
                let (alone, two) = (outcome(&["a"], net, &b), outcome(&["a", "c"], net, &b));
                got += &format!("{paths} | {length} s | {when} | {alone} | {two}\n");
            }
        }
    }
    assert_eq!(got, COMBINATIONS);
}

/// Paths of `b`, length of the outage, unclear time of `b`, the row when only `a` failed, the row
/// when `a` and `c` failed.
const COMBINATIONS: &str = "\
Wi-Fi | 3 s | none | local, b up | partial, b up
Wi-Fi | 3 s | inner 1 s | - | partial
Wi-Fi | 3 s | start | - | shared
Wi-Fi | 3 s | end | - | shared
Wi-Fi | 3 s | all | - | shared
Wi-Fi | 20 s | none | local, b up | partial, b up
Wi-Fi | 20 s | inner 1 s | local, b up | partial, b up
Wi-Fi | 20 s | start | - | partial
Wi-Fi | 20 s | end | - | partial
Wi-Fi | 20 s | all | - | shared
Wi-Fi | 7200 s | none | local, b up | partial, b up
Wi-Fi | 7200 s | inner 1 s | local, b up | partial, b up
Wi-Fi | 7200 s | start | - | partial
Wi-Fi | 7200 s | end | - | partial
Wi-Fi | 7200 s | all | - | shared
Wi-Fi unclear, cable up | 3 s | none | local, b up | partial, b up
Wi-Fi unclear, cable up | 3 s | inner 1 s | - | partial
Wi-Fi unclear, cable up | 3 s | start | - | partial
Wi-Fi unclear, cable up | 3 s | end | - | partial
Wi-Fi unclear, cable up | 3 s | all | - | partial
Wi-Fi unclear, cable up | 20 s | none | local, b up | partial, b up
Wi-Fi unclear, cable up | 20 s | inner 1 s | local, b up | partial, b up
Wi-Fi unclear, cable up | 20 s | start | - | partial
Wi-Fi unclear, cable up | 20 s | end | - | partial
Wi-Fi unclear, cable up | 20 s | all | - | partial
Wi-Fi unclear, cable up | 7200 s | none | local, b up | partial, b up
Wi-Fi unclear, cable up | 7200 s | inner 1 s | local, b up | partial, b up
Wi-Fi unclear, cable up | 7200 s | start | - | partial
Wi-Fi unclear, cable up | 7200 s | end | - | partial
Wi-Fi unclear, cable up | 7200 s | all | - | partial
Wi-Fi and cable unclear | 3 s | none | local, b up | partial, b up
Wi-Fi and cable unclear | 3 s | inner 1 s | - | partial
Wi-Fi and cable unclear | 3 s | start | - | shared
Wi-Fi and cable unclear | 3 s | end | - | shared
Wi-Fi and cable unclear | 3 s | all | - | shared
Wi-Fi and cable unclear | 20 s | none | local, b up | partial, b up
Wi-Fi and cable unclear | 20 s | inner 1 s | local, b up | partial, b up
Wi-Fi and cable unclear | 20 s | start | - | partial
Wi-Fi and cable unclear | 20 s | end | - | partial
Wi-Fi and cable unclear | 20 s | all | - | shared
Wi-Fi and cable unclear | 7200 s | none | local, b up | partial, b up
Wi-Fi and cable unclear | 7200 s | inner 1 s | local, b up | partial, b up
Wi-Fi and cable unclear | 7200 s | start | - | partial
Wi-Fi and cable unclear | 7200 s | end | - | partial
Wi-Fi and cable unclear | 7200 s | all | - | shared
";

#[path = "not_measured_tests.rs"]
mod not_measured_tests;

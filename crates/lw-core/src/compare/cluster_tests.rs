//! Tests of the `not_confirmed` rows (task 0599). Synthetic data only.
use super::*;
use crate::analyze::{IfaceReport, Report, TrustLevel};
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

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

/// From, to, points that stayed up, parts that the detail names (1: the plain detail).
type Row = (i64, i64, &'static [&'static str], usize);

/// Case, outage of `p`, failures of `a`, the not_confirmed rows.
type Case = (&'static str, (i64, i64), &'static [(i64, i64)], &'static [Row]);

/// The polluted point `p` failed once; the clean point `c` stayed up; the clean point `a` failed at
/// `clean`. The tolerance is 2 s, so a clean failure hides 2 s on each side of it.
#[test]
fn a_short_part_of_a_polluted_outage_is_no_row_of_its_own() {
    let cases: [Case; 7] = [
        ("no clean failure", (2395, 2425), &[], &[(2395, 2425, &["a", "c"], 1)]),
        ("one short outage alone", (2395, 2398), &[], &[(2395, 2398, &["a", "c"], 1)]),
        ("two short parts", (2395, 2415), &[(2400, 2410)], &[(2395, 2415, &["c"], 2)]),
        ("short, then long", (2395, 4200), &[(2400, 2410)], &[(2395, 4200, &["c"], 2)]),
        ("long, then short", (600, 2415), &[(2400, 2410)], &[(600, 2415, &["c"], 2)]),
        // 9 s is short, 10 s is an outage of its own.
        ("long, 9 s, long", (600, 4200), &[(2000, 2010), (2023, 2033)], &[(600, 2021, &["c"], 2), (2035, 4200, &["a", "c"], 1)]),
        (
            "long, 10 s, long",
            (600, 4200),
            &[(2000, 2010), (2024, 2034)],
            &[(600, 1998, &["a", "c"], 1), (2012, 2022, &["a", "c"], 1), (2036, 4200, &["a", "c"], 1)],
        ),
    ];
    for (case, polluted, clean, want) in cases {
        let points =
            vec![point("a", TrustLevel::Clean, clean), point("c", TrustLevel::Clean, &[]), point("p", TrustLevel::Polluted, &[polluted])];
        let rep = compare(points, &CompareOpts::default());
        let rows: Vec<_> = rep.correlated.iter().filter(|c| c.kind == CorrelatedKind::NotConfirmed).collect();
        assert_eq!(rows.len(), want.len(), "{case}: {rows:#?}");
        for (row, (from, to, up, parts)) in rows.iter().zip(want) {
            assert_eq!((row.start, row.end), (t(*from), t(*to)), "{case}");
            assert_eq!((&row.affected[..], &row.unaffected[..]), (&["p".to_string()][..], &names(up)[..]), "{case}");
            assert!(row.detail.contains("not confirmed by a clean observer"), "{case}: {}", row.detail);
            assert_eq!(row.detail.contains(&format!("{parts} parts of one outage")), *parts > 1, "{case}: {}", row.detail);
        }
        let note = rep.findings_msg.iter().find(|m| m.code == "cf_polluted").expect(case);
        assert_eq!(note.args["n"], want.len().to_string(), "{case}: the count is the rows");
        // The failures of the clean point keep their own rows.
        assert_eq!(rep.correlated.len() - rows.len(), clean.len(), "{case}");
    }
}

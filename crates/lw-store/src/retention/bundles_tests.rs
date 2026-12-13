//! The table of the bundle rules (task 0326 round 2d; ADR 0013 D3 steps 4.2 to 4.5, D7): each row
//! names the bundles and days that a pass deletes, and why.

use super::super::plan::{AgeLimit, Day, plan};
use super::super::protect::Protect;
use super::*;
use crate::model::Retention;
use crate::model::RetentionRule::{Budget, BundleAge, BundleShare, FreeSpace};

const MIB: u64 = 1024 * 1024;
const TODAY: u64 = 400;

fn d(n: u64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2025, 1, 1).unwrap().checked_add_days(Days::new(n)).unwrap()
}

/// A day file of `session` at `n`; the session `live` ends today.
fn day(session: &str, n: u64, bytes: u64) -> Day {
    let last = if session == "live" { d(TODAY) } else { d(n) };
    Day { session: session.into(), day: d(n), disk: bytes, budget: bytes, claimed: false, session_last: last }
}

/// A bundle `key` of the session `old`, `age` days before today, written on its onset day.
fn bundle(key: &str, age: u64, bytes: u64, read: bool, network: bool) -> Bundle {
    let day = d(TODAY - age);
    Bundle { session: "old".into(), key: key.into(), day, written: Some(day), bytes, read, kept_first: network }
}

/// `b`, written `age` days before today (an outage that ended later than its onset day).
fn written(b: Bundle, age: u64) -> Bundle {
    Bundle { written: Some(d(TODAY - age)), ..b }
}

struct Row {
    name: &'static str,
    cfg: Retention,
    days: Vec<Day>,
    bundles: Vec<Bundle>,
    /// The clock state allows the age rules (`stable`).
    stable: bool,
    free: Option<u64>,
    want_days: Vec<(u64, RetentionRule)>,
    want: Vec<(&'static str, RetentionRule)>,
    waits: bool,
    over: Option<u64>,
}

impl Row {
    fn want_only(self, want: Vec<(&'static str, RetentionRule)>) -> Row {
        Row { want, ..self }
    }
}

fn base(name: &'static str, cfg: Retention, bundles: Vec<Bundle>) -> Row {
    Row {
        name,
        cfg,
        days: vec![day("live", TODAY, 1)],
        bundles,
        stable: true,
        free: None,
        want_days: vec![],
        want: vec![],
        waits: false,
        over: None,
    }
}

fn age_on() -> Retention {
    Retention { max_age_days: 30, ..Retention::default() }
}

/// Retention on with a budget that no row reaches: no age rule for day files, no share limit.
fn big() -> Retention {
    budget(1 << 50)
}

/// A budget with a bundle share of 50 %, so that the share rule does not act in the budget rows.
fn budget(max_bytes: u64) -> Retention {
    Retention { max_bytes, bundle_share_pct: 50, ..Retention::default() }
}

fn rows() -> Vec<Row> {
    age_rows().into_iter().chain(size_rows()).chain(written_rows()).collect()
}

/// Rule 1: the age of read (180 days) and unread (365 days) bundles.
fn age_rows() -> Vec<Row> {
    vec![
        Row {
            want: vec![("r181", BundleAge)],
            ..base(
                "a read bundle of 181 days goes by age; one of 180 days stays",
                age_on(),
                vec![bundle("r181", 181, 1, true, true), bundle("r180", 180, 1, true, true)],
            )
        },
        Row {
            want: vec![("u366", BundleAge)],
            ..base(
                "max_bytes = 0: an unread bundle of 366 days goes, 364 and 200 days stay",
                age_on(),
                vec![bundle("u366", 366, 1, false, true), bundle("u364", 364, 1, false, true), bundle("u200", 200, 1, false, false)],
            )
        },
        Row {
            stable: false,
            waits: true,
            ..base(
                "a clock not stable deletes no bundle by age; the old ones wait",
                age_on(),
                vec![bundle("r181", 181, 1, true, true), bundle("u366", 366, 1, false, true)],
            )
        },
        Row {
            cfg: Retention { bundle_max_age_days: 0, ..age_on() },
            ..base("bundle_max_age_days = 0: no age limit for read bundles", age_on(), vec![bundle("r300", 300, 1, true, true)])
        },
        base("retention off deletes no bundle", Retention::default(), vec![bundle("r400", 399, 1, true, false)]),
    ]
}

/// Rules 2 to 4: share, budget, free space.
fn size_rows() -> Vec<Row> {
    let share_cfg = Retention { max_bytes: 1000 * MIB, bundle_share_pct: 10, ..Retention::default() };
    vec![
        Row {
            want: vec![("r-local", BundleShare), ("r-net", BundleShare)],
            ..base(
                "share: read bundles go, not network-caused first, until 10 % of max_bytes",
                share_cfg.clone(),
                vec![
                    bundle("u-old", 300, 60 * MIB, false, false),
                    bundle("r-net", 100, 60 * MIB, true, true),
                    bundle("r-local", 20, 60 * MIB, true, false),
                ],
            )
        },
        base(
            "share: unread bundles over the share stay",
            share_cfg,
            vec![bundle("u1", 300, 90 * MIB, false, false), bundle("u2", 200, 90 * MIB, false, true)],
        ),
        Row {
            days: vec![day("old", 300, 20), day("live", TODAY - 1, 35), day("live", TODAY, 35)],
            want_days: vec![(300, Budget)],
            want: vec![("r-local", Budget)],
            ..base(
                "budget: the unprotected day first, then a read bundle (not network-caused first)",
                budget(100),
                vec![bundle("u", 300, 15, false, false), bundle("r-net", 100, 15, true, true), bundle("r-local", 10, 15, true, false)],
            )
        },
        Row {
            days: vec![day("old", 300, 20), day("live", TODAY - 1, 35), day("live", TODAY, 35)],
            want_days: vec![(300, Budget)],
            want: vec![("r-local", Budget), ("r-net", Budget), ("u-local", Budget), ("u-net", Budget)],
            over: Some(70),
            ..base(
                "budget: all read bundles before the unread ones; protected data stays over",
                budget(60),
                vec![
                    bundle("u-net", 300, 10, false, true),
                    bundle("u-local", 10, 5, false, false),
                    bundle("r-net", 100, 5, true, true),
                    bundle("r-local", 10, 5, true, false),
                ],
            )
        },
        Row {
            days: vec![day("live", TODAY, 40)],
            over: Some(80),
            ..base(
                "budget: a bundle of today or yesterday stays",
                budget(10),
                vec![bundle("r0", 0, 20, true, false), bundle("r1", 1, 20, false, false)],
            )
        },
        Row {
            free: Some(0),
            days: vec![day("old", 300, 100 * MIB), day("live", TODAY, 1)],
            want_days: vec![(300, FreeSpace)],
            want: vec![("r", FreeSpace)],
            ..base(
                "free space: the unprotected day, then read bundles; unread ones stay",
                big(),
                vec![bundle("u", 350, MIB, false, false), bundle("r", 100, MIB, true, true)],
            )
        },
        Row {
            free: Some(0),
            ..base(
                "free space: with only unread bundles nothing goes",
                big(),
                vec![bundle("u1", 350, 100 * MIB, false, false), bundle("u2", 200, 100 * MIB, false, true)],
            )
        },
    ]
}

/// Review 0326 r3 f3: a bundle written today or yesterday stays, also when its onset is older.
fn written_rows() -> Vec<Row> {
    vec![
        Row {
            // The bundles (60) stay under the share cap (100 %); the total (110) is over the budget
            // by 50: without the write-day rule `r9`, `r2` and `u2` all go (60 freed), with it only
            // `r2` goes and 90 bytes of protected data stay over (review 0483 r1 f2).
            days: vec![day("live", TODAY, 50)],
            over: Some(90),
            ..base(
                "budget: a bundle with onset 2 days ago, written today or yesterday, stays (review 0326 r3 f3)",
                Retention { bundle_share_pct: 100, ..budget(60) },
                vec![
                    written(bundle("u2", 2, 20, false, false), 0),
                    written(bundle("r9", 9, 20, true, false), 1),
                    bundle("r2", 2, 20, true, false),
                ],
            )
            .want_only(vec![("r2", Budget)])
        },
        base(
            "share: a read bundle written today stays (review 0326 r3 f3)",
            Retention { max_bytes: 1000 * MIB, bundle_share_pct: 10, ..Retention::default() },
            vec![written(bundle("r30", 30, 90 * MIB, true, false), 0), written(bundle("r20", 20, 90 * MIB, true, false), 0)],
        ),
        Row {
            free: Some(0),
            ..base(
                "free space: a read bundle written today stays (review 0326 r3 f3)",
                big(),
                vec![written(bundle("r", 100, MIB, true, false), 0)],
            )
        },
    ]
}

#[test]
fn the_bundle_table() {
    let mut failed = Vec::new();
    for row in rows() {
        if let Err(e) = std::panic::catch_unwind(|| check(&row)) {
            failed.push(format!("{}: {}", row.name, e.downcast_ref::<String>().cloned().unwrap_or_default()));
        }
    }
    assert!(failed.is_empty(), "{} rows failed:\n{}", failed.len(), failed.join("\n"));
}

fn check(row: &Row) {
    let live_newest = row.days.iter().filter(|x| x.session == "live").map(|x| x.day).max();
    let input = Input {
        cfg: &row.cfg,
        min_free_bytes: 200 * MIB,
        days: &row.days,
        bundles: &row.bundles,
        other_bytes: 0,
        protect: Protect { today: d(TODAY), live: "live", live_newest, incident: None },
        newest: Some(d(TODAY)),
        age: AgeLimit { days: if row.stable { 10 } else { 0 }, bundles: row.stable, ..AgeLimit::default() },
        free: row.free,
    };
    let p = plan(&input);
    let got: Vec<(&str, RetentionRule)> = p.bundles.iter().map(|&(k, r)| (row.bundles[k].key.as_str(), r)).collect();
    assert_eq!(got, row.want, "bundles: {}", row.name);
    let days: Vec<(NaiveDate, RetentionRule)> = p.delete.iter().map(|&(k, r)| (row.days[k].day, r)).collect();
    let want_days: Vec<(NaiveDate, RetentionRule)> = row.want_days.iter().map(|&(n, r)| (d(n), r)).collect();
    assert_eq!(days, want_days, "days: {}", row.name);
    assert_eq!(p.bundle_age_waits, row.waits, "waits: {}", row.name);
    assert_eq!(p.over_budget_bytes, row.over, "over budget: {}", row.name);
}

/// Review 0326 r3 f4: `index.json`, the `read/` marks and a head file count in the retention total
/// as other bytes; a written bundle counts as a bundle, once.
#[test]
fn the_other_files_of_evidence_count_in_the_total() {
    use crate::evidence::{Trigger, index, mark_read};
    use chrono::TimeZone;
    let d = tempfile::tempdir().unwrap();
    let s = d.path().join("live");
    crate::evidence::make_dirs(&s).unwrap();
    let onset = chrono::Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
    let t = Trigger { kind: EvidenceKind::Outage, onset, end: onset, paths: vec![], network_caused: Some(true), live: None };
    let written = index::Outcome::Written { bytes: 100, over_target: false };
    let key = index::update(&s, |i| {
        let k = index::add_pending(i, &s, &t);
        index::finish(i, &k, &written, onset);
        k
    })
    .unwrap();
    let ev = s.join(EVIDENCE_DIR);
    fs::write(ev.join(format!("{key}.json.gz")), vec![b'x'; 100]).unwrap();
    mark_read(&s, &key).unwrap();
    fs::write(ev.join("outage-20260602T000000Z.head.json.gz"), vec![b'h'; 30]).unwrap();
    let len = |p: PathBuf| fs::metadata(p).unwrap().len();
    let marks: u64 = fs::read_dir(ev.join(crate::evidence::READ_DIR)).unwrap().flatten().map(|e| len(e.path())).sum();
    let found = list(d.path());
    assert_eq!(found.bundles.iter().map(|b| b.bytes).collect::<Vec<_>>(), [100]);
    assert!(len(ev.join("index.json")) > 0);
    assert_eq!(found.other_bytes, len(ev.join("index.json")) + marks + 30);
}

/// Review 0483 r1 f3 (docs/CONTRACTS.md, Evidence bundles): when the index of a session does not
/// read, no bundle of it is listed, so none is deleted, and the bytes of its bundle files count in
/// the retention total as other bytes. A readable index lists the same file as a bundle.
#[test]
fn the_bundle_files_of_a_session_with_a_broken_index_count_as_other_bytes() {
    let d = tempfile::tempdir().unwrap();
    let ev = d.path().join("live").join(EVIDENCE_DIR);
    fs::create_dir_all(&ev).unwrap();
    fs::write(ev.join("index.json"), b"{ not json").unwrap();
    fs::write(ev.join("outage-20260601T120000Z.json.gz"), vec![b'x'; 100]).unwrap();
    let found = list(d.path());
    assert!(found.bundles.is_empty(), "a bundle of a session with a broken index is listed: it could be deleted");
    assert_eq!(found.other_bytes, 100 + b"{ not json".len() as u64, "the bundle file is not in the total");
}

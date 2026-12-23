//! The four stored places of a verdict (task 0770): what a released linkwatch and this one read.

use super::*;
use crate::daily_summary::{DailyOutage, DailyRead, DailySummary};
use crate::model::{EvidenceIndex, EvidenceLive, EvidenceRead, evidence_read};
use serde_json::json;

/// The verdict names of v1.1.1, copied. Never add a name: released readers know only these.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OldVerdict {
    AllOk,
    WifiProblem,
    WiredProblem,
    RouterProblem,
    LineProblem,
    InternetProblem,
    UpstreamProblem,
    Dns,
    Mixed,
    SinglePath,
    Unknown,
}

const AT: &str = "2026-03-01T12:00:00Z";

/// Each place: its name, its JSON for a verdict by this version, and the verdict it reads back.
struct Place {
    name: &'static str,
    write: fn(Verdict) -> Value,
    read: fn(Value) -> Vec<Verdict>,
    /// The keys of the verdicts in the written JSON, as JSON pointers.
    verdicts: &'static [&'static str],
}

fn event(v: Verdict) -> Value {
    let rec = Record::Event(EventKind::VerdictChange { from: v, to: v, prev_duration_s: 2.0, host_stalled: false });
    let env = Envelope { v: 1, run: "r".into(), seq: 1, ts: AT.parse().unwrap(), mono_ns: 0, rec };
    serde_json::to_value(env).unwrap()
}

fn read_event(v: Value) -> Vec<Verdict> {
    let env = Envelope::from_line(v.to_string().as_bytes()).expect("a readable line");
    let Record::Event(EventKind::VerdictChange { from, to, .. }) = env.rec else { panic!("{v}") };
    vec![from, to]
}

/// The frozen daily file with one outage of `v`.
fn daily(v: Verdict) -> Value {
    let mut file: Value = serde_json::from_str(include_str!("../../../../testdata/compat/daily-v2.json")).unwrap();
    let outage: DailyOutage = serde_json::from_value(file["outages"][0].clone()).unwrap();
    file["outages"] = json!([DailyOutage { verdict: v, ..outage }]);
    file
}

fn read_daily(v: Value) -> Vec<Verdict> {
    let DailyRead::Read(s) = DailySummary::from_json(v.to_string().as_bytes()) else { panic!("{v}") };
    s.outages.iter().map(|o| o.verdict).collect()
}

/// The frozen evidence index with one report part of `v`.
fn index(v: Verdict) -> Value {
    let file = include_bytes!("../../../../testdata/compat/evidence/index-v1.json");
    let EvidenceRead::Read(mut i) = evidence_read::<EvidenceIndex>(file) else { panic!("the frozen index") };
    i.entries.retain(|e| e.report.is_some());
    i.entries.truncate(1);
    i.entries[0].report.as_mut().expect("a report part").verdict = v;
    serde_json::to_value(i).unwrap()
}

fn read_index(v: Value) -> Vec<Verdict> {
    let EvidenceRead::Read(i) = evidence_read::<EvidenceIndex>(v.to_string().as_bytes()) else { panic!("{v}") };
    i.entries.iter().filter_map(|e| e.report.as_ref()).map(|r| r.verdict).collect()
}

fn live(v: Verdict) -> Value {
    serde_json::to_value(EvidenceLive { verdict: Some(v), canary: None, network_caused: Some(true) }).unwrap()
}

fn read_live(v: Value) -> Vec<Verdict> {
    let l: EvidenceLive = serde_json::from_value(v).unwrap();
    assert_eq!(l.network_caused, Some(true), "the other fields stay");
    l.verdict.into_iter().collect()
}

const PLACES: [Place; 4] = [
    Place { name: "event", write: event, read: read_event, verdicts: &["/from", "/to"] },
    Place { name: "daily summary", write: daily, read: read_daily, verdicts: &["/outages/0/verdict"] },
    Place { name: "evidence index", write: index, read: read_index, verdicts: &["/entries/0/report/verdict"] },
    Place { name: "evidence bundle", write: live, read: read_live, verdicts: &["/verdict"] },
];

/// The mark keys in a JSON text.
fn marks(v: &Value) -> usize {
    v.to_string().matches("router_unproven").count()
}

#[test]
fn an_old_reader_parses_every_stored_verdict_and_this_one_gets_it_back() {
    for p in PLACES {
        for v in Verdict::ALL {
            let written = (p.write)(v);
            for at in p.verdicts {
                let old: OldVerdict = serde_json::from_value(written.pointer(at).cloned().unwrap_or_default())
                    .unwrap_or_else(|e| panic!("{}: v1.1.1 does not read {v:?} at {at}: {e}", p.name));
                assert_eq!(old == OldVerdict::Mixed, [Verdict::Mixed, Verdict::RouterOrBeyond].contains(&v), "{}: {v:?}", p.name);
            }
            // Only the new value has the mark: the bytes of all other sessions stay as they were.
            let want = if v == Verdict::RouterOrBeyond { p.verdicts.len() } else { 0 };
            assert_eq!(marks(&written), want, "{}: {v:?}", p.name);
            assert_eq!((p.read)(written), vec![v; p.verdicts.len()], "{}", p.name);
        }
    }
}

/// The exact line: its keys and their order are those of v1.1.1.
#[test]
fn the_line_of_an_old_verdict_does_not_change() {
    let line =
        |from, to, host_stalled| serde_json::to_string(&EventKind::VerdictChange { from, to, prev_duration_s: 2.5, host_stalled }).unwrap();
    assert_eq!(
        line(Verdict::AllOk, Verdict::Mixed, true),
        r#"{"kind":"verdict_change","from":"all_ok","to":"mixed","prev_duration_s":2.5,"host_stalled":true}"#
    );
    assert_eq!(
        line(Verdict::RouterOrBeyond, Verdict::AllOk, false),
        r#"{"kind":"verdict_change","from":"mixed","from_router_unproven":true,"to":"all_ok","prev_duration_s":2.5}"#
    );
    let none = EvidenceLive { verdict: None, canary: None, network_caused: None };
    assert_eq!(serde_json::to_string(&none).unwrap(), "{}");
    assert_eq!(serde_json::from_str::<EvidenceLive>("{}").unwrap(), none);
}

/// A mark alone, and `mixed` alone, are the plain stored value.
#[test]
fn half_a_pair_is_the_stored_value() {
    for p in PLACES {
        let mut dns = (p.write)(Verdict::RouterOrBeyond);
        for at in p.verdicts {
            *dns.pointer_mut(at).unwrap() = json!("dns");
        }
        assert_eq!((p.read)(dns), vec![Verdict::Dns; p.verdicts.len()], "{}: the mark beside another value", p.name);
    }
    assert_eq!(from_stored(Verdict::Mixed, false), Verdict::Mixed);
}

/// A name of a later linkwatch: the record stays, and its verdict is not known.
#[test]
fn a_verdict_of_a_later_version_reads_as_unknown() {
    for p in PLACES {
        let mut later = (p.write)(Verdict::Dns);
        for at in p.verdicts {
            *later.pointer_mut(at).unwrap() = json!("from_a_later_version");
        }
        assert_eq!((p.read)(later), vec![Verdict::Unknown; p.verdicts.len()], "{}", p.name);
    }
}

#[test]
fn the_web_api_has_the_full_name_at_any_depth() {
    let rec = Record::Event(EventKind::VerdictChange {
        from: Verdict::Mixed,
        to: Verdict::RouterOrBeyond,
        prev_duration_s: 2.0,
        host_stalled: false,
    });
    let env = Envelope { v: 1, run: "r".into(), seq: 1, ts: AT.parse().unwrap(), mono_ns: 0, rec };
    let shown = serde_json::to_value(InFull(&env)).unwrap();
    assert_eq!((&shown["from"], &shown["to"]), (&json!("mixed"), &json!("router_or_beyond")));
    let mut bundle = json!({ "live": live(Verdict::RouterOrBeyond), "events": [event(Verdict::RouterOrBeyond)] });
    in_full(&mut bundle);
    assert_eq!(bundle["live"]["verdict"], "router_or_beyond");
    assert_eq!(bundle["events"][0]["to"], "router_or_beyond");
    assert_eq!((marks(&shown), marks(&bundle)), (0, 0));
}

/// `summary.json`: an old reader gets names that it knows, this one gets the exact values back, and
/// a session without the new verdict has the bytes of before.
#[test]
fn the_summary_has_old_names_and_reads_back_exactly() {
    let rows = [
        (
            json!({"router_or_beyond": 60.3, "mixed": 0.1, "all_ok": 9.0}),
            Verdict::RouterOrBeyond,
            json!({"mixed": 60.3 + 0.1, "all_ok": 9.0}),
        ),
        (json!({"router_or_beyond": 60.3}), Verdict::RouterOrBeyond, json!({"mixed": 60.3})),
        (json!({"router_or_beyond": 1.0, "dns": 2.0}), Verdict::Dns, json!({"mixed": 1.0, "dns": 2.0})),
        (json!({"mixed": 60.3, "all_ok": 9.0}), Verdict::Mixed, json!({"mixed": 60.3, "all_ok": 9.0})),
    ];
    for (seconds, verdict, old_seconds) in rows {
        let full = json!({"verdict": verdict.as_str(), "verdict_seconds": seconds, "ticks": 3});
        let mut stored = full.clone();
        summary_to_stored(&mut stored);
        assert_eq!(stored["verdict"], to_stored(verdict).0.as_str());
        assert_eq!(stored["verdict_seconds"], old_seconds);
        assert_eq!(stored == full, full["verdict_seconds"].get("router_or_beyond").is_none(), "{full}");
        in_full(&mut stored);
        assert_eq!(stored, full);
    }
}

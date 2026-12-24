//! Task 0428: the mark "bad now" through the router. The owner makes a mark (`POST /api/mark`);
//! a guest is refused; the note reaches the owner only (design canary-mark-and-stats §1.2 rule 2).

use super::guest_tests::{cookie, get, guest, start_with};
use super::pairing_route_tests::req;
use super::test_util::{AUTH, JSON};
use super::*;
use crate::model::{EventKind, IfaceRole, LinkState, Mark, MarkSource, PathState, Record};
use chrono::{DateTime, TimeZone, Utc};
use lw_run::mark_intake::desk;
use lw_store::synth::{self, SynthSession};
use std::path::Path;

const NOTE: &str = "call froze PLANTED-NOTE";

fn t(s: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap() + chrono::Duration::seconds(s)
}

fn sample(bad: bool) -> Record {
    let link = LinkState { present: true, up: true, carrier: true, ..Default::default() };
    let s = serde_json::json!({
        "iface": "wlo1", "role": IfaceRole::Wifi, "link": link, "net": {"ok": if bad { 0 } else { 3 }, "of": 3},
        "gw": {"ok": !bad}, "rx_delta": 0, "tx_delta": 0, "speedtest_active": false,
        "state": if bad { PathState::LanDown } else { PathState::Ok },
    });
    Record::Sample(serde_json::from_value(s).unwrap())
}

/// The session `past` as a guest names it (task 0840).
const PAST: &str = "20260301T120000Z";

/// A stopped session `past`: 5 minutes, one path, good; a mark with a note at 60 s. The synthetic
/// store runs its own runtime, so a test makes the session on a blocking thread.
async fn past_session(data: &Path) {
    let data = data.to_path_buf();
    tokio::task::spawn_blocking(move || write_past(&data)).await.unwrap();
}

fn write_past(data: &Path) {
    let mut meta = synth::meta("past", t(0));
    meta.config = serde_json::json!({"intervals": {"probe_ms": 1000}});
    let mut s = SynthSession::create(data, &meta, t(0)).unwrap();
    let mark = Mark { id: "m-20260301T120100Z-0001".into(), at: t(60), source: MarkSource::Web, note: Some(NOTE.into()), late: false };
    for second in 0..300 {
        let mut recs = vec![sample(false)];
        if second == 61 {
            recs.push(Record::Event(EventKind::Mark(mark.clone())));
        }
        s.write(t(second), recs);
    }
    s.finish().unwrap();
}

async fn post_mark(addr: SocketAddr, auth: &str, body: &str) -> (u16, String) {
    let (c, _, b) = req(addr, "POST", "/api/mark", &[auth, JSON], body).await;
    (c, b)
}

/// Hard case: a guest token for `POST /api/mark` is refused and makes no mark. The owner makes
/// one; a double click is one mark (429 with the id of the first); a long note is refused; with
/// no session running the answer says so.
#[tokio::test]
async fn the_owner_makes_a_mark_and_a_guest_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    desk().close();
    assert_eq!(post_mark(addr, AUTH, "{}").await.0, 503, "no session runs");

    let got: Arc<std::sync::Mutex<Vec<Mark>>> = Arc::default();
    let g = got.clone();
    desk().open(Arc::new(move |m| {
        g.lock().unwrap().push(m);
        true
    }));
    let (c, b) = post_mark(addr, &gc, r#"{"note":"guest"}"#).await;
    assert_eq!(c, 403, "a guest: {b}");
    assert_eq!(post_mark(addr, JSON, "{}").await.0, 401, "no token");
    let long = format!(r#"{{"note":"{}"}}"#, "x".repeat(201));
    assert_eq!(post_mark(addr, AUTH, &long).await.0, 400);
    assert_eq!(post_mark(addr, AUTH, r#"{"ago_s":3601}"#).await.0, 400);
    assert!(got.lock().unwrap().is_empty(), "a refused request makes no mark");

    let (c, b) = post_mark(addr, AUTH, &format!(r#"{{"note":"{NOTE}","ago_s":30}}"#)).await;
    assert_eq!(c, 200, "{b}");
    let id = test_util::json(&b)["mark"]["id"].as_str().unwrap().to_string();
    assert!(b.contains(NOTE), "the owner gets the note back: {b}");
    let (c, b) = post_mark(addr, AUTH, "{}").await;
    assert_eq!(c, 429, "{b}");
    assert!(b.contains(&id), "the id of the first: {b}");
    desk().close();
    let marks = got.lock().unwrap();
    assert_eq!((marks.len(), marks[0].source, marks[0].note.as_deref()), (1, MarkSource::Web, Some(NOTE)));
}

/// The note of a stored mark reaches the owner (`GET /api/marks`, the events) and never a guest;
/// the report lists the mark with its lookup line and holds no note for anyone.
#[tokio::test]
async fn the_note_reaches_the_owner_only_and_the_report_lists_the_mark() {
    let dir = tempfile::tempdir().unwrap();
    past_session(dir.path()).await;
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    let (c, owner) = get(addr, "/api/marks?session=past", AUTH).await;
    assert_eq!(c, 200, "{owner}");
    assert!(owner.contains(NOTE) && owner.contains("no_fault"), "{owner}");
    let (c, seen) = get(addr, &format!("/api/marks?session={PAST}"), &gc).await;
    assert_eq!(c, 200, "{seen}");
    assert!(seen.contains("no_fault") && !seen.contains(NOTE), "a guest got the note: {seen}");
    for (auth, id) in [(AUTH, "past"), (gc.as_str(), PAST)] {
        let (c, rep) = get(addr, &format!("/api/report?session={id}"), auth).await;
        assert_eq!(c, 200, "{rep}");
        let v = test_util::json(&rep);
        assert_eq!(v["marks"][0]["msg"]["code"], "mk_no_fault", "{rep}");
        assert!(!rep.contains(NOTE), "the report holds no note: {rep}");
    }
    let (_, owner) = get(addr, "/api/sessions/past/events", AUTH).await;
    assert!(owner.contains(NOTE), "{owner}");
    let (_, seen) = get(addr, &format!("/api/sessions/{PAST}/events"), &gc).await;
    assert!(seen.contains("\"mark\"") && !seen.contains(NOTE), "a guest got the note in the events: {seen}");
}

/// The pack lists the mark for every reader; the note reaches only an `admin` pack of the owner.
/// A guest that asks for `admin`, and the owner's `isp` or `landlord` pack, never hold it.
#[tokio::test]
async fn the_note_reaches_only_the_owner_admin_pack() {
    let dir = tempfile::tempdir().unwrap();
    past_session(dir.path()).await;
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    let gc = cookie(&guest(addr, "guest-k7mq").await);
    let pack_of = |id: &str, aud: &str, fmt: &str| format!("/api/support-report?sessions={id}&audience={aud}&format={fmt}");
    let (c, b) = get(addr, &pack_of("past", "admin", "json"), AUTH).await;
    assert_eq!(c, 200, "{b}");
    assert!(b.contains(NOTE), "the owner admin pack: {b}");
    for fmt in ["json", "md", "html", "text"] {
        for (id, aud, auth) in [(PAST, "admin", gc.as_str()), ("past", "isp", AUTH), ("past", "landlord", AUTH)] {
            let (c, b) = get(addr, &pack_of(id, aud, fmt), auth).await;
            assert_eq!(c, 200, "{aud} {fmt}: {b}");
            assert!(b.contains("12:01:00") && !b.contains(NOTE), "{aud} {fmt}: {b}");
        }
    }
}

/// Review 0428 r1 f3: the Markdown export lists the mark in a table "Marks" (EN, and UK with
/// `lang=uk`); it holds no note, for the owner either.
#[tokio::test]
async fn the_markdown_export_lists_the_marks_without_the_note() {
    let dir = tempfile::tempdir().unwrap();
    past_session(dir.path()).await;
    let (addr, _) = start_with(dir.path(), false, Live::new()).await;
    for (lang, heading, line) in [
        ("en", "## Marks \"bad now\"", "| 2026-03-01 12:01:00 | web | linkwatch saw no fault at this time. |"),
        ("uk", "## Позначки «погано зараз»", "| 2026-03-01 12:01:00 | веб | linkwatch не бачив збою в цей час. |"),
    ] {
        let (c, md) = get(addr, &format!("/api/report/export?session=past&format=md&lang={lang}"), AUTH).await;
        assert_eq!(c, 200, "{md}");
        assert!(md.contains(heading) && md.contains(line), "{lang}: {md}");
        assert!(!md.contains(NOTE), "{lang}: the Markdown holds no note");
    }
    let (c, b) = get(addr, "/api/report/export?session=past&format=md&lang=ru", AUTH).await;
    assert_eq!(c, 400, "{b}");
}

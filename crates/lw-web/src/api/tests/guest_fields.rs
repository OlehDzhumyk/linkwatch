//! Task 0840, review r1: the rule of each field by itself (f7), words of the page as names (f2), and
//! the names after a change of the sessions (f1, f6, f7).
//!
//! The rule for free text finds a name in any field of an answer, so with long names it hides the
//! loss of the rule of a field. The names here have 2 characters: free text keeps them.

use super::guest_routes::{FREE, PAST, PAST2, body, call, fixture, meta, write_meta};
use crate::live::Live;
use crate::model::{Envelope, EventKind, Record, SessionMeta};
use crate::{AppState, Role, WebRouterOpts};
use std::path::Path;
use std::sync::Arc;

const SITE: &str = r#"
[[unit_type]]
id = "Qt"
width_m = 10.0
depth_m = 8.0
rooms = [{ id = "Qr", name = "Qn", rect = [0, 0, 10, 8] }]
points = [{ id = "Qp", at = [9.0, 7.0], kind = "router" }]
fixed = [{ name = "Qa", rect = [8, 0, 2, 3] }]
doors = [{ from = [0, 3], to = [0, 4], kind = "exit", label = "Qd" }]

[[building]]
id = "Qb"
name = "Qh"
units = [{ id = "Qf", type = "Qt", floor = 0, label = "Qu" }, { id = "Qg", type = "Qt", floor = 1, label = "Qv" }]

[[plan]]
point = "Qb/Qf/Qr"
hours = 8
note = "Qo"
"#;
/// Every name of [`SITE`], the label and the free point of the sessions.
const NAMES: [&str; 17] = ["Qt", "Qr", "Qn", "Qp", "Qa", "Qd", "Qb", "Qh", "Qf", "Qu", "Qg", "Qv", "Qo", "Ql", "Qx", "Qy", "Qz"];
const ROOM: &str = "20260301T120000Z_Qb_Qf_Qr";
const SHELF: &str = "20260301T130000Z_Qx";
const RUNNING: &str = "20260301T140000Z_Qx";

/// The meta of the test session [`FREE`] with this id, start, point and label.
pub(super) fn meta_of(id: &str, point: &str, label: &str) -> SessionMeta {
    let start = chrono::NaiveDateTime::parse_from_str(&id[..16], "%Y%m%dT%H%M%SZ").unwrap().and_utc();
    SessionMeta { session: id.into(), started: start, point: Some(point.into()), label: Some(label.into()), ..meta(FREE) }
}

/// A server state over these stored sessions; `live`: the running one.
pub(super) async fn state_of(data: &Path, stored: Vec<SessionMeta>, live: Option<SessionMeta>, site: Option<&str>) -> AppState {
    let dir = data.to_path_buf();
    tokio::task::spawn_blocking(move || stored.iter().for_each(|m| write_meta(&dir, m))).await.unwrap();
    let site = site.map(|s| Arc::new(crate::site::Site::parse(s).unwrap()));
    let state = Live::new();
    state.update(|s| s.session = live);
    let (_, stop) = tokio::sync::watch::channel(false);
    AppState::new(state, data.to_path_buf(), site, None, None, WebRouterOpts::default(), stop)
}

/// A new running session: the names of the guests are made again.
pub(super) fn run(state: &AppState, m: SessionMeta) {
    state.live.update(|s| s.session = Some(m));
}

/// The route, the field, what the owner reads there and what a guest reads there (`None`: null or absent).
const FIELDS: &[(&str, &str, &str, Option<&str>)] = &[
    ("/api/status", "/session/label", "Ql", None),
    ("/api/status", "/session/point", "Qx", Some("place-1")),
    ("/api/control", "/label", "Ql", None),
    ("/api/control", "/point", "Qx", Some("place-1")),
    ("/api/sessions", "/sessions/0/label", "Ql", None),
    ("/api/sessions", "/sessions/0/point", "Qx", Some("place-1")),
    ("/api/sessions", "/sessions/0/summary/label", "Ql", None),
    ("/api/sessions", "/sessions/0/summary/point", "Qx", Some("place-1")),
    ("/api/sessions/{room}/summary", "/label", "Ql", None),
    ("/api/sessions/{room}/summary", "/point", "Qb/Qf/Qr", Some("building-1/unit-1/room-1")),
    ("/api/compare?sessions={room},{shelf}", "/sessions/0/point", "Qb/Qf/Qr", Some("building-1/unit-1/room-1")),
    ("/api/compare?sessions={room},{shelf}", "/sessions/1/point", "Qx", Some("place-1")),
    ("/api/compare?sessions={room},{shelf}", "/sessions/0/rf/router_point", "Qb/Qf/Qp", Some("building-1/unit-1/point-1")),
    ("/api/site", "/buildings/0/id", "Qb", Some("building-1")),
    ("/api/site", "/buildings/0/name", "Qh", Some("building-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/id", "Qf", Some("unit-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/full_id", "Qb/Qf", Some("building-1/unit-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/label", "Qu", Some("unit-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/type", "Qt", Some("type-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/doors/0/label", "Qd", None),
    ("/api/site", "/buildings/0/floors/0/units/0/fixed/0/name", "Qa", Some("area-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/points/0/id", "Qp", Some("point-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/points/0/full_id", "Qb/Qf/Qp", Some("building-1/unit-1/point-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/points/0/name", "Qp", Some("point-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/id", "Qr", Some("room-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/full_id", "Qb/Qf/Qr", Some("building-1/unit-1/room-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/name", "Qn", Some("room-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/rf/router_point", "Qb/Qf/Qp", Some("building-1/unit-1/point-1")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/above/0/point", "Qb/Qg/Qr", Some("building-1/unit-2/room-2")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/above/0/name", "Qn", Some("room-2")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/above/0/unit", "Qb/Qg", Some("building-1/unit-2")),
    ("/api/site", "/buildings/0/floors/0/units/0/rooms/0/above/0/unit_label", "Qv", Some("unit-2")),
    ("/api/site", "/current_point", "Qx", Some("place-1")),
    ("/api/plan", "/items/0/point", "Qb/Qf/Qr", Some("building-1/unit-1/room-1")),
    ("/api/plan", "/items/0/name", "Qn", Some("room-1")),
    ("/api/plan", "/items/0/building", "Qb", Some("building-1")),
    ("/api/plan", "/items/0/building_name", "Qh", Some("building-1")),
    ("/api/plan", "/items/0/unit", "Qf", Some("unit-1")),
    ("/api/plan", "/items/0/unit_label", "Qu", Some("unit-1")),
    ("/api/plan", "/items/0/note", "Qo", None),
    ("/api/plan", "/current_point", "Qx", Some("place-1")),
];

#[tokio::test]
async fn each_field_with_a_name_has_its_own_rule() {
    let dir = tempfile::tempdir().unwrap();
    let stored = vec![meta_of(ROOM, "Qb/Qf/Qr", "Ql"), meta_of(SHELF, "Qx", "Ql")];
    let state = state_of(dir.path(), stored, Some(meta_of(RUNNING, "Qx", "Ql")), Some(SITE)).await;
    let mut failed = Vec::new();
    for (route, field, stored, shown) in FIELDS {
        let target = |ids: [&str; 2]| route.replace("{room}", ids[0]).replace("{shelf}", ids[1]);
        let (code, owner) = body(&state, Role::Owner, &target([ROOM, SHELF])).await;
        let at = owner.pointer(field).and_then(|v| v.as_str());
        if (code, at) != (200, Some(*stored)) {
            failed.push(format!("{route} {field}: owner {code} {at:?}, want {stored}"));
        }
        let (code, guest) = body(&state, Role::View, &target(["20260301T120000Z", "20260301T130000Z"])).await;
        let at = guest.pointer(field).and_then(|v| v.as_str());
        if (code, at) != (200, *shown) {
            failed.push(format!("{route} {field}: guest {code} {at:?}, want {shown:?}"));
        }
        let text = guest.to_string();
        let kept: Vec<_> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| NAMES.contains(w)).collect();
        if !kept.is_empty() {
            failed.push(format!("{route}: a guest got {kept:?}"));
        }
    }
    assert!(failed.is_empty(), "{} failures:\n{}", failed.len(), failed.join("\n"));
}

/// A full id (`Qb/Qf/Qp`) is long, so free text finds it. The ids of this site have the form of our
/// neutral ids, and free text keeps those.
#[tokio::test]
async fn each_field_with_a_full_id_has_its_own_rule() {
    let own = [("Qb", "building-9"), ("Qf", "unit-9"), ("Qg", "unit-8"), ("Qr", "room-9"), ("Qp", "point-9")];
    let site = own.iter().fold(SITE.to_string(), |s, (from, to)| s.replace(from, to));
    let dir = tempfile::tempdir().unwrap();
    let room = "building-9/unit-9/room-9";
    let (a, b) = (meta_of(ROOM, room, "Ql"), meta_of(SHELF, room, "Ql"));
    let state = state_of(dir.path(), vec![a, b], None, Some(&site)).await;
    let (router, seen_router) = ("building-9/unit-9/point-9", "building-1/unit-1/point-1");
    let seen_room = "building-1/unit-1/room-1";
    let in_site = "/buildings/0/floors/0/units/0/rooms/0";
    let compare = "/api/compare?sessions=ROOM,SHELF";
    let rows = [
        (compare, "/sessions/0/point".to_string(), room, seen_room),
        (compare, "/sessions/0/rf/router_point".into(), router, seen_router),
        ("/api/site", format!("{in_site}/rf/router_point"), router, seen_router),
        ("/api/site", format!("{in_site}/full_id"), room, seen_room),
        ("/api/site", format!("{in_site}/above/0/point"), "building-9/unit-8/room-9", "building-1/unit-2/room-2"),
        ("/api/plan", "/items/0/point".into(), room, seen_room),
        ("/api/sessions", "/sessions/0/point".into(), room, seen_room),
        ("/api/sessions", "/sessions/0/summary/point".into(), room, seen_room),
    ];
    let mut failed = Vec::new();
    for (route, field, stored, shown) in rows {
        let ask = async |role, a: &str, b: &str| body(&state, role, &route.replace("ROOM", a).replace("SHELF", b)).await.1;
        let owner = ask(Role::Owner, ROOM, SHELF).await;
        let guest = ask(Role::View, "20260301T120000Z", "20260301T130000Z").await;
        let got = [&owner, &guest].map(|v| v.pointer(&field).and_then(|v| v.as_str()).map(str::to_string));
        if got != [Some(stored.to_string()), Some(shown.to_string())] {
            failed.push(format!("{route} {field}: {got:?}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Review r1 f2: a page with a name such as `table` is, for a guest, the page with any other name.
#[tokio::test]
async fn a_name_that_is_a_word_of_the_page_changes_no_tag_no_style_and_no_key() {
    let mut pages = Vec::new();
    for [point, shelf, label] in [["table", "strong", "style"], ["Qroom", "Qshelf", "Qlabel"]] {
        let dir = tempfile::tempdir().unwrap();
        let stored = vec![meta_of("20260301T150000Z_a", point, label), meta_of("20260301T160000Z_b", shelf, "episodes")];
        let state = state_of(dir.path(), stored, None, None).await;
        let mut texts = Vec::new();
        for target in [
            "/api/support-report?sessions=20260301T150000Z&format=html",
            "/api/support-report?sessions=20260301T150000Z&format=md",
            "/api/support-report?sessions=20260301T150000Z,20260301T160000Z&format=json",
            "/api/report/export?session=20260301T150000Z&format=md",
            "/api/report/export?session=20260301T150000Z&format=json",
            "/api/compare?sessions=20260301T150000Z,20260301T160000Z&format=md",
            "/api/compare?sessions=20260301T150000Z,20260301T160000Z",
            "/api/report?session=20260301T150000Z",
        ] {
            let (code, text) = call(&state, Role::View, target).await;
            assert_eq!(code, 200, "{target}: {text}");
            texts.push((target, without_now(&text)));
        }
        assert!(texts[0].1.contains("<table") && texts[0].1.contains("<style"), "{}", texts[0].1);
        pages.push(texts);
    }
    for ((target, words), (_, plain)) in pages[0].iter().zip(&pages[1]) {
        let changed: Vec<_> = words.lines().zip(plain.lines()).filter(|(a, b)| a != b).take(5).collect();
        assert!(words == plain, "{target}: {changed:?}");
    }
}

/// `text` without its lines and values of the time of the request.
fn without_now(text: &str) -> String {
    let year = chrono::Utc::now().format("%Y-").to_string();
    let body = text.split_once('\n').map_or("", |(_, b)| b);
    let mut parts = body.split(&year);
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |out, p| out + "NOW" + p.trim_start_matches(|c: char| c.is_ascii_digit() || "-:.TZ ".contains(c)))
}

/// Review r1 f1, through the routes: the ids of a list that is old.
#[tokio::test]
async fn an_id_of_an_old_list_gives_404_after_a_deletion() {
    let f = fixture().await;
    let (_, list) = body(&f.state, Role::View, "/api/sessions").await;
    let ids: Vec<&str> = list["sessions"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    let [_, second, first] = ids[..] else { panic!("{ids:?}") };
    std::fs::remove_dir_all(f.state.data_dir.join(PAST2)).unwrap();
    run(&f.state, meta(FREE));
    let open = async |id: &str| body(&f.state, Role::View, &format!("/api/report?session={id}")).await;
    let (_, unknown) = open("20260301T120000Z.0123456789abcdef").await;
    for id in [first, second] {
        let (code, text) = open(id).await;
        let want = unknown.to_string().replace("20260301T120000Z.0123456789abcdef", id);
        assert_eq!((code, text.to_string()), (404, want));
    }
    let (code, rep) = open("20260301T120000Z").await;
    assert_eq!((code, rep["session"].as_str()), (200, Some("20260301T120000Z")), "{PAST} is alone now");
}

/// Review r1 f7: a guest reads the names of a new running session at once, not after 30 s.
#[tokio::test]
async fn a_new_running_session_renews_the_names() {
    let f = fixture().await;
    let point = async || body(&f.state, Role::View, "/api/control").await.1["point"].clone();
    assert_eq!(point().await, "building-1/unit-1/point-2");
    run(&f.state, meta_of("20260301T150000Z_Qnew", "Qnew cellar", "Qnight"));
    assert_eq!(point().await, "place-2");
    let (_, status) = body(&f.state, Role::View, "/api/status").await;
    assert_eq!(status["session"]["session"], "20260301T150000Z", "{status}");
}

/// Review r1 f6: a deletion moves the number of a place, and the export of before is not used again.
#[tokio::test]
async fn an_export_has_the_names_of_now() {
    let dir = tempfile::tempdir().unwrap();
    let (gone, kept) = ("20260301T120000Z_Qone", "20260301T130000Z_Qb_Qf_Qspot");
    let stored = vec![meta_of(gone, "Qone", "Qlabel"), meta_of(kept, "Qhouse/Qflat/Qspot", "Qlabel")];
    let last = stored[1].started + chrono::TimeDelta::seconds(299);
    let state = state_of(dir.path(), stored, None, None).await;
    // A text of the report that names the point.
    let restart = EventKind::TaskRestart { task: "store".into(), error: "nothing at Qhouse/Qflat/Qspot".into() };
    let line = Envelope { v: 1, run: "r".into(), seq: 9000, ts: last, mono_ns: 0, rec: Record::Event(restart) };
    let file = dir.path().join(kept).join(crate::store::stream_file_name(crate::model::Stream::Events, last.date_naive()));
    let mut file = std::fs::OpenOptions::new().append(true).open(file).unwrap();
    std::io::Write::write_all(&mut file, (serde_json::to_string(&line).unwrap() + "\n").as_bytes()).unwrap();
    let export = async || call(&state, Role::View, "/api/report/export?session=20260301T130000Z&format=json").await.1;
    let before = export().await;
    assert!(before.contains("place-2") && !before.contains("place-1"), "{before}");
    std::fs::remove_dir_all(dir.path().join(gone)).unwrap();
    run(&state, meta_of("20260301T140000Z_Qb_Qf_Qspot", "Qhouse/Qflat/Qspot", "Qlabel"));
    let after = export().await;
    assert!(after.contains("place-1") && !after.contains("place-2"), "{after}");
}

/// Review r1 f3: the copy for a guest is not made on the async thread; the owner has no copy.
#[tokio::test]
async fn the_copy_for_a_guest_is_made_off_the_async_thread() {
    use crate::api::{guest_names::Reader, guest_view::answer};
    let here = std::thread::current().id();
    for (reader, same) in [(Reader::Owner, true), (Reader::Guest(Default::default()), false)] {
        let (tx, rx) = std::sync::mpsc::channel();
        answer(&reader, move || {
            tx.send(std::thread::current().id()).unwrap();
            axum::response::IntoResponse::into_response(())
        })
        .await;
        assert_eq!(rx.recv().unwrap() == here, same);
    }
}

/// Review r1 f4: the cause of a 500 in the journal has no data directory, no point and no name.
#[tokio::test]
async fn the_cause_in_the_journal_names_no_place() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("attic data");
    std::fs::create_dir_all(data.join("kitchen")).unwrap();
    let state = state_of(&data, vec![meta_of(FREE, "Qfree nook", "Qlabel")], None, None).await;
    let names = state.guest_names.get(&state).await;
    let d = data.display();
    let rows = [
        (format!("read {d}/{FREE}/events.jsonl: denied"), "read <dir>/20260301T130000Z/events.jsonl: denied"),
        (format!("read {d}/20260101T000000Z_Attic/meta.json"), "read <dir>/20260101T000000Z/meta.json"),
        (format!("read {d}/kitchen: denied"), "read <dir>/<dir>: denied"),
        (format!("read {d}/cellar/meta.json: gone"), "read <dir>/<dir>/meta.json: gone"),
        ("the point Qfree nook\nhas no plan".into(), "the point place-1 has no plan"),
        ("Not a directory (os error 20)".into(), "Not a directory (os error 20)"),
    ];
    for (cause, want) in rows {
        assert_eq!(crate::api::cause::journal_text(&data, &cause, &names), want, "{cause}");
    }
}

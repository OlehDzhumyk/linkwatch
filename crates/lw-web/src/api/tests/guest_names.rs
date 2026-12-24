//! Task 0840: the one mapping of places and sessions for a guest (`guest_names`).

use crate::api::guest_names::{GuestNames, Known, SessionIds};
use crate::site::Site;
use chrono::{DateTime, TimeDelta, Utc};

const SITE: &str = r#"
[[unit_type]]
id = "flat"
width_m = 10.0
depth_m = 8.0
rooms = [{ id = "R1", name = "Bedroom", rect = [0, 0, 5, 8] }, { id = "K", name = "Кухня", rect = [5, 0, 5, 8] }]
points = [{ id = "router", at = [9.0, 7.0], kind = "router" }]

[[building]]
id = "B1"
name = "Mill House"
units = [{ id = "F1", type = "flat", floor = 0 }, { id = "unit-1", type = "flat", floor = 1, label = "Attic" }]
"#;

/// A session `id` that started `at` seconds after 2026-03-01 12:00:00 UTC.
fn known(id: &str, at: i64, point: Option<&str>, label: Option<&str>) -> Known {
    let started = "2026-03-01T12:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::seconds(at);
    Known { id: id.into(), started, point: point.map(Into::into), label: label.map(Into::into) }
}

fn with_site(sessions: Vec<Known>) -> GuestNames {
    GuestNames::new(Some(&Site::parse(SITE).unwrap()), sessions, &mut SessionIds::default().with_key().unwrap())
}

/// What a guest reads for `text`.
fn hidden(n: &GuestNames, text: &str) -> String {
    n.hide(text).unwrap_or_else(|| text.into())
}

#[test]
fn each_place_has_its_own_neutral_id_in_the_hierarchy_of_the_site() {
    let n = with_site(vec![known("20260301T120000Z_Desk", 0, Some("Desk"), None)]);
    let rows = [
        ("B1", "building-1"),
        ("B1/F1", "building-1/unit-1"),
        ("B1/F1/R1", "building-1/unit-1/room-1"),
        ("B1/F1/K", "building-1/unit-1/room-2"),
        ("B1/F1/router", "building-1/unit-1/point-1"),
        ("B1/unit-1", "building-1/unit-2"),
        ("B1/unit-1/R1", "building-1/unit-2/room-3"),
        ("Desk", "place-1"),
        ("B1/F1/never-seen", "place"),
    ];
    for (id, want) in rows {
        assert_eq!(n.place(id), want, "{id}");
    }
}

/// The names do not depend on the sessions when the site file knows the point.
#[test]
fn a_new_session_moves_no_place_and_no_earlier_id() {
    let first = || known("20260301T120000Z_Desk", 0, Some("Desk"), None);
    let before = with_site(vec![first()]);
    let after = with_site(vec![first(), known("20260301T130000Z_Sofa", 3600, Some("Sofa"), None)]);
    for n in [&before, &after] {
        assert_eq!((n.place("Desk"), n.place("B1/F1/R1")), ("place-1", "building-1/unit-1/room-1"));
        assert_eq!(n.session_id("20260301T120000Z_Desk"), "20260301T120000Z");
    }
    assert_eq!(after.place("Sofa"), "place-2");
}

/// The names of the sessions `ids`, that all started at one time. `kept`: the ids of the process.
fn of_one_stamp(ids: &[&str], kept: &mut SessionIds) -> GuestNames {
    GuestNames::new(None, ids.iter().map(|id| known(id, 0, None, None)).collect(), kept)
}

#[test]
fn sessions_of_one_stamp_get_different_ids_and_none_the_bare_stamp() {
    let ids = ["20260301T120000Z_Desk", "20260301T120000Z_Desk-2", "20260301T120000Z", "kitchen night"];
    let n = of_one_stamp(&ids, &mut SessionIds::default().with_key().unwrap());
    let shown: std::collections::BTreeSet<_> = ids.iter().map(|id| n.session_id(id)).collect();
    assert_eq!(shown.len(), ids.len(), "{shown:?}");
    // A directory that a person named shows its start.
    let form = |s: &String| s.strip_prefix("20260301T120000Z.").is_some_and(|x| x.len() == 16 && x.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(shown.iter().all(form), "{shown:?}");
    // Another process has another key: nobody can calculate the suffix of a guessed point.
    let other = of_one_stamp(&ids, &mut SessionIds::default().with_key().unwrap());
    assert!(ids.iter().all(|id| other.session_id(id) != n.session_id(id)), "the suffix depends on the stored id only");
    assert_eq!(n.session_id("20260101T000000Z_Attic-3"), "20260101T000000Z", "a deleted session");
    assert_eq!(n.session_id("attic"), "", "a deleted directory that a person named");
}

/// Review r1 f1: whatever sessions come and go, an id that a guest got opens its session or nothing.
#[test]
fn an_old_guest_id_never_opens_another_session() {
    let (a, b, c) = ("20260301T120000Z_Desk", "20260301T120000Z_Sofa", "20260301T120000Z_Attic");
    let mut kept = SessionIds::default().with_key().unwrap();
    let mut given = std::collections::HashMap::<String, &str>::new();
    let states: [&[&str]; 8] = [&[a], &[a, b], &[b], &[b, c], &[c], &[a, b, c], &[a], &[c, a]];
    for state in states {
        let names = std::sync::Arc::new(of_one_stamp(state, &mut kept));
        for id in state {
            let first = given.entry(names.session_id(id)).or_insert(id);
            assert_eq!(first, id, "{state:?}: one id for two sessions");
        }
        let reader = crate::api::guest_names::Reader::Guest(names);
        for (shown, id) in &given {
            assert!(reader.stored_id(shown).is_none_or(|now| now == *id), "{state:?}: {shown} opens another session");
        }
        assert!(state.iter().all(|id| reader.stored_id(&reader.session_id(id)) == Some(*id)), "{state:?}: a session does not open");
    }
    assert_eq!(given.get("20260301T120000Z"), Some(&a), "a session alone with its stamp has the bare stamp");
}

/// Review r1 f3: the work for a text does not grow with the number of names. A search of each name in
/// each text takes about 25 s here (measured in a debug build). The work runs in a thread and the test
/// waits a fixed time that is far above the time of one pass, so a busy host cannot fail it.
#[test]
fn many_names_do_not_make_a_text_slow() {
    let many = (0..2000).map(|i| known(&format!("s{i}"), i, Some(&format!("Desk{i} east")), Some(&format!("evening {i}"))));
    let n = with_site(many.collect());
    let text = format!("Desk1999 east, evening 1500: {}", "no name of a place is here. ".repeat(10));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let all = (0..2000).all(|_| hidden(&n, &text).starts_with("place-2000, [hidden]: no name"));
        let _ = tx.send(all);
    });
    assert!(rx.recv_timeout(std::time::Duration::from_secs(10)).expect("the work grows with the number of names"));
}

/// H4: free text loses the names that the service knows. The words of our findings stay.
#[test]
fn free_text_loses_the_known_names_only() {
    let n = with_site(vec![
        known("20260301T120000Z_B1_F1_R1", 0, Some("B1/F1/R1"), Some("night 4")),
        known("20260301T130000Z_Desk", 3600, Some("Desk"), Some("wifi")),
    ]);
    let rows = [
        ("open /data/20260301T120000Z_B1_F1_R1/events.jsonl", "open /data/20260301T120000Z/events.jsonl"),
        ("moved to 20260201T000000Z_B1_F1_R1-2.", "moved to 20260201T000000Z."),
        ("B1/F1/R1 lost the router", "building-1/unit-1/room-1 lost the router"),
        ("B1_F1_R1: no link", "building-1/unit-1/room-1: no link"),
        ("Mill House, Attic, Desk (night 4)", "building-1, unit-2, place-1 ([hidden])"),
        // Two flats have a room with this name: the text does not say which.
        ("Bedroom and Кухня", "[hidden] and [hidden]"),
        // A part of a longer word, a common word, a code and an evidence key stay.
        ("Desktop on wifi", "Desktop on wifi"),
        ("wifi_only", "wifi_only"),
        ("outage-20260301T120000Z", "outage-20260301T120000Z"),
        // What a guest copy has made already does not change again.
        ("building-1/unit-1/room-1 (20260301T120000Z)", "building-1/unit-1/room-1 (20260301T120000Z)"),
    ];
    for (text, want) in rows {
        assert_eq!(hidden(&n, text), want, "{text}");
    }
}

/// The rule for a slug holds for a session that nobody knows, also when the names could not be read.
#[test]
fn without_names_no_id_and_no_place_goes_out_as_stored() {
    let n = GuestNames::default();
    assert_eq!((n.place("Desk"), n.place_name("B1/F1/R1")), ("place", "place"));
    assert_eq!((n.type_name("flat"), n.area_name("Bath"), n.doors("B1/F1").len()), ("type", "area", 0));
    assert_eq!(hidden(&n, "20260301T120000Z_Desk ended"), "20260301T120000Z ended");
}

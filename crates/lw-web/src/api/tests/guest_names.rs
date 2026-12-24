//! Task 0840: the one mapping of places and sessions for a guest (`guest_names`).

use crate::api::guest_names::{GuestNames, Known};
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
    GuestNames::new(Some(&Site::parse(SITE).unwrap()), sessions)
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

#[test]
fn sessions_of_one_stamp_get_different_ids() {
    let ids = ["20260301T120000Z_Desk", "20260301T120000Z_Desk-2", "20260301T120000Z", "kitchen night"];
    let n = GuestNames::new(None, ids.iter().map(|id| known(id, 0, None, None)).collect());
    let shown: Vec<_> = ids.iter().map(|id| n.session_id(id)).collect();
    // The bare stamp keeps its id; a directory that a person named shows its start.
    assert_eq!(shown, ["20260301T120000Z.2", "20260301T120000Z.3", "20260301T120000Z", "20260301T120000Z.4"]);
    assert_eq!(n.session_id("20260101T000000Z_Attic-3"), "20260101T000000Z", "a deleted session");
    assert_eq!(n.session_id("attic"), "", "a deleted directory that a person named");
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

//! Task 0815: a TOML error of the site file has the file, the line, a known key and a fixed text.

use crate::errors::{KEYS, VALUES};
use crate::{Site, SiteFile};
use std::collections::BTreeSet;

/// The error of `Site::load` for a file with `text`, in each form that a caller can print. `FAKE`
/// marks an invented value: a TOML error never holds it.
fn load_error(name: &str, text: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("site.toml");
    std::fs::write(&path, text).unwrap();
    let e = Site::load(&path).map(|_| ()).expect_err(name);
    let all = format!("{e}\n{e:#}\n{e:?}\n{:?}", e.chain().map(ToString::to_string).collect::<Vec<_>>());
    assert!(!all.contains("FAKE"), "{name}: the error is not a fixed text: {all}");
    let shown = e.to_string();
    let rest = shown.strip_prefix(&format!("site file {}: ", path.display()));
    rest.unwrap_or_else(|| panic!("{name}: the error does not name the file: {shown}")).to_string()
}

/// Checks rows of (case, file, the start of the error).
fn check(rows: &[(&str, &str, &str)]) {
    let wrong: Vec<String> = rows
        .iter()
        .map(|(name, text, want)| (name, load_error(name, text), want))
        .filter(|(_, got, want)| !got.starts_with(*want))
        .map(|(name, got, want)| format!("{name}\n  got  {got}\n  want {want}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_toml_error_has_the_line_and_a_fixed_text() {
    let rows: &[(&str, &str, &str)] = &[
        ("no closing quote", "[[building]]\nid = \"B1\"\nname = \"FAKE-1\n", "line 3, key name: the closing quote is missing"),
        ("no closing quote, CRLF", "[[building]]\r\nid = \"B1\"\r\nname = \"FAKE-1\r\n", "line 3, key name: the closing quote is missing"),
        ("no closing quote, no last newline", "[[building]]\nname = \"FAKE-1", "line 2, key name: the closing quote is missing"),
        ("no quotes", "[[building]]\naddress = FAKE 1\n", "line 2, key address: the value is not valid: a text must be in quotes"),
        (
            "wrong type",
            "[[building]]\nid = \"B1\"\nunits = \"FAKE-1\"\n",
            "line 3, key units: wrong type of value; it must be a list in [ ]",
        ),
        (
            "wrong type in an inline table",
            "[[building]]\nid = \"B1\"\nunits = [\n  { id = \"F1\", type = \"flat\", floor = \"FAKE-1\" },\n]\n",
            "line 4: wrong type of value; it must be a whole number from -2147483648 to 2147483647, without quotes",
        ),
        (
            "wrong type in the second table",
            "[[building]]\nid = \"B1\"\n[[building]]\nid = 5\nname = \"FAKE-1\"\n",
            "line 4, key id: wrong type",
        ),
        (
            "number too large",
            "[[unit_type]]\nwidth_m = 1\nname = \"FAKE-1\"\nid = 99999999999999999999999\n",
            "line 4, key id: the value is outside",
        ),
        (
            "list too short",
            "[[point]]\nid = \"FAKE-1\"\nat = [1]\n",
            "line 3, key at: wrong number of values; it must be a list of 2 numbers in [ ]",
        ),
        (
            "text in a list of numbers",
            "[[point]]\nat = [1, \"FAKE-1\"]\n",
            "line 2, key at: wrong type of value; it must be a number, without",
        ),
        ("unknown key", "[[building]]\nFAKE-1 = \"FAKE-2\"\n", "line 2: unknown key; the keys of this table are id, name, address, units"),
        ("unknown key in quotes", "[[building]]\n\"FAKE 1\" = \"FAKE-2\"\n", "line 2: unknown key; the keys of this table are id, name"),
        (
            "unknown table",
            "[[FAKE-1]]\nid = \"FAKE-2\"\n",
            "line 1: unknown key; the keys of this table are unit_type, building, point, plan",
        ),
        (
            "unknown word",
            "[[point]]\nid = \"FAKE-2\"\nat = [1, 1]\nkind = \"FAKE-1\"\n",
            "line 4, key kind: the value is not permitted; the permitted values are router, ap",
        ),
        ("missing key", "[[building]]\nid = \"B1\"\n[[building]]\nname = \"FAKE-1\"\n", "line 3, key building: the key id is missing"),
        ("duplicate key", "[[building]]\nname = \"FAKE-1\"\nname = \"FAKE-2\"\n", "line 3, key name: duplicate key"),
        ("duplicate key in quotes", "[[building]]\nname = \"FAKE-1\"\n\"name\" = \"FAKE-2\"\n", "line 3: duplicate key"),
        (
            "rectangle too short",
            "[[unit_type]]\nid = \"FAKE-1\"\nwidth_m = 9\ndepth_m = 9\nrooms = [{ rect = [0, 0] }]\n",
            "line 5, key rooms: wrong number of values; it must be a list of 4 numbers in [ ]",
        ),
        (
            "number of 50 digits",
            "[[building]]\nid = 99999999999999999999999999999999999999999999999999\nname = \"FAKE-1\"\n",
            "line 2, key id: the value is outside its limits: the number is too large",
        ),
        ("open multi-line text", "[[building]]\naddress = \"\"\"\nFAKE-1\nname = FAKE-2\n", "line 4: the closing quote is missing"),
        (
            "inside a multi-line text",
            "[[building]]\naddress = \"\"\"\nname = FAKE-1\u{1}\n\"\"\"\n",
            "line 3: a character between the quotes",
        ),
        ("after a multi-line text", "[[building]]\naddress = \"\"\"\nFAKE-1\n\"\"\"\nname = 5\n", "line 5, key name: wrong type of value"),
    ];
    check(rows);
}

/// The rows for a table name in the wrong form.
#[test]
fn the_error_of_a_table_name_is_true_for_each_cause() {
    let rows: &[(&str, &str, &str)] = &[
        (
            "table with one bracket",
            "[building]\nid = \"FAKE-1\"\n",
            "line 1, key building: this table is one of a list: write [[building]], not [building]",
        ),
        (
            "no table above, two brackets",
            "[[building.units]]\nid = \"FAKE-1\"\n",
            "line 1, key building.units: wrong form of a table name: a list of tables has [[ ]], a table has [ ], and the table above it (building) comes first",
        ),
        (
            "no table above, one bracket",
            "[building.units]\nid = \"FAKE-1\"\n",
            "line 1, key building.units: wrong form of a table name: a list of tables has [[ ]], a table has [ ], and the table above it (building) comes first",
        ),
        (
            "no table above, rooms",
            "[[unit_type.rooms]]\nid = \"FAKE-1\"\n",
            "line 1, key unit_type.rooms: wrong form of a table name: a list of tables has [[ ]], a table has [ ], and the table above it (unit_type) comes first",
        ),
        (
            "one bracket below a table",
            "[[building]]\nid = \"FAKE-1\"\n[building.units]\nid = \"F1\"\n",
            "line 3, key building.units: wrong form of a table name: a list of tables has [[ ]], a table has [ ], and the table above it (building) comes first",
        ),
    ];
    check(rows);
}

/// The names that the reader itself lists for an unknown key or word.
fn listed(text: &str) -> Vec<String> {
    let e = toml::from_str::<SiteFile>(text).unwrap_err();
    let (_, names) = e.message().rsplit_once(", expected ").unwrap();
    names.split('`').skip(1).step_by(2).map(String::from).collect()
}

#[test]
fn the_word_lists_are_the_lists_of_the_reader() {
    let keys = ["zz = 1", "[[unit_type]]\nzz = 1", "[[building]]\nzz = 1", "[[point]]\nzz = 1", "[[plan]]\nzz = 1"].map(listed);
    let inner = ["rooms", "points", "fixed", "walls", "doors"].map(|k| listed(&format!("[[unit_type]]\n{k} = [{{ zz = 1 }}]")));
    let units = listed("[[building]]\nunits = [{ zz = 1 }]");
    let want: BTreeSet<String> = keys.into_iter().chain(inner).flatten().chain(units).collect();
    assert_eq!(KEYS.iter().map(ToString::to_string).collect::<BTreeSet<_>>(), want, "KEYS in errors.rs");
    let words = ["points = [{ kind", "walls = [{ material", "doors = [{ swing", "doors = [{ kind"];
    let want: BTreeSet<String> = words.iter().flat_map(|w| listed(&format!("[[unit_type]]\n{w} = \"zz\" }}]"))).collect();
    assert_eq!(VALUES.iter().map(ToString::to_string).collect::<BTreeSet<_>>(), want, "VALUES in errors.rs");
}

/// The hardware address of a point is not in the error; the point and the key are.
#[test]
fn a_wrong_hardware_address_names_the_point_and_the_key() {
    let head = "[[unit_type]]\nid = \"flat\"\nwidth_m = 9\ndepth_m = 9\n[[building]]\nid = \"B1\"\nunits = [{ id = \"F1\", type = \"flat\", floor = 0 }]\n";
    let rows = [("mac = \"FAKE-1\"", "mac"), ("bssids = [\"02:00:00:00:00:01\", \"FAKE-1\"]", "bssids[1]")];
    for (line, key) in rows {
        let got = load_error(key, &format!("{head}[[point]]\nid = \"B1/F1/desk\"\nat = [1, 1]\n{line}\n"));
        assert!(got.starts_with(&format!("point \"B1/F1/desk\": {key} is an invalid MAC/BSSID")), "{got}");
    }
}

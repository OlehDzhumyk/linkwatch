//! Task 0804: configuration errors name the line, the key and a fixed text.

use super::Config;
use crate::config::errors::{KEYS, VALUES};
use std::collections::BTreeSet;

/// An invented value: each error is a fixed text without it.
const VALUE: &str = "FAKEVALUE-1";
const SNAPSHOT: &str = include_str!("../../../testdata/compat/config-keys.txt");

/// The error of `Config::load` for a file with `text`, in each form that a caller can print.
fn load_error(text: &str) -> Option<String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("linkwatch.toml");
    std::fs::write(&path, text).unwrap();
    let e = Config::load(Some(&path)).err()?;
    assert!(e.to_string().starts_with(&format!("invalid config {}: ", path.display())), "{e}");
    let all = format!("{e}\n{e:#}\n{e:?}\n{:?}", e.chain().map(ToString::to_string).collect::<Vec<_>>());
    assert!(!all.contains("FAKEVALUE"), "the error of {text:?} is not a fixed text: {all}");
    Some(e.to_string().split_once(".toml: ").unwrap().1.to_string())
}

/// (table header or "", key) of each listed key.
fn listed() -> Vec<(String, String)> {
    let keys = SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains(" = "));
    keys.map(|k| match k.rsplit_once('.') {
        None => (String::new(), k.to_string()),
        Some((t, k)) => match t.strip_suffix("[]") {
            Some(a) => (format!("[[{a}]]"), k.to_string()),
            None => (format!("[{t}]"), k.to_string()),
        },
    })
    .collect()
}

#[test]
fn the_key_list_is_the_list_of_the_reader() {
    let mut want = BTreeSet::new();
    for l in SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains(" = ")) {
        want.extend(l.split('.').map(|p| p.trim_end_matches("[]")));
    }
    assert_eq!(KEYS.iter().copied().collect::<BTreeSet<_>>(), want, "KEYS in config/errors.rs");
    let words: BTreeSet<_> = SNAPSHOT.lines().filter_map(|l| l.split_once(" = \"")).map(|(_, v)| v.trim().trim_end_matches('"')).collect();
    assert_eq!(VALUES.iter().copied().collect::<BTreeSet<_>>(), words, "VALUES in config/errors.rs");
}

/// Each kind of error, for each key of each table: the error has the line and a fixed text, the key
/// when it is on that line.
#[test]
fn each_error_kind_for_each_key_has_the_line_and_a_fixed_text() {
    const V: &str = VALUE;
    // The lines after the table header. `K` is the key. The line of the error counts from the first
    // of them; `true`: that line has the key.
    let kinds: &[(&str, String, usize, bool, &str)] = &[
        ("no closing quote", format!("K = \"{V}\n"), 1, true, "the closing quote is missing"),
        ("no closing quote at the end", format!("K = '{V}"), 1, true, "the closing quote is missing"),
        ("no quotes", format!("K = {V}\n"), 1, true, "a text must be in quotes"),
        ("text after the value", format!("K = \"a\" {V}\n"), 1, true, "text after the end of the value"),
        ("value on the next line", format!("K =\n\"{V}\"\n"), 2, false, "a value on the same line"),
        ("open multi-line text", format!("K = \"\"\"\n{V}\n"), 2, false, "the closing quote is missing"),
        ("control character", format!("K = \"{V}\u{1}\"\n"), 1, true, "a character between the quotes"),
        ("bad escape", format!("K = \"{V}\\q\"\n"), 1, true, "a \\ in the text"),
        ("value as a key", format!("{V} = 1\n"), 1, false, "unknown key; the keys of this table are "),
        ("value as a key alone", format!("{V}\n"), 1, false, "a value on the same line"),
        ("value as a table", format!("[{V}]\n"), 1, false, "unknown key; the keys of this table are profile, "),
        ("value as an open table", format!("[{V}\n"), 1, false, "a closing bracket is missing"),
        ("wrong type", format!("K = [[\"{V}\"]]\n"), 1, true, "wrong type of value; it must be "),
        ("duplicate", format!("K = \"a\"\nK = \"{V}\"\n"), 2, true, "duplicate key"),
        ("CRLF", format!("K = \"{V}\r\n"), 1, true, "the closing quote is missing"),
        ("tab", format!("\tK\t=\t\"{V}\t{V}\n"), 1, true, "the closing quote is missing"),
        ("not ASCII before it", format!("# \u{439}\u{44f} \u{20ac}\nK = \"\u{e9} {V}\n"), 2, true, "the closing quote is missing"),
        ("typographic quotes", format!("K = \u{201c}{V}\u{201d}\n"), 1, true, "a text must be in quotes"),
    ];
    let mut wrong = Vec::new();
    for (table, key) in listed() {
        for (kind, body, line, on_line, want) in kinds {
            let head = if table.is_empty() { 0 } else { 1 };
            let text = format!("{table}{}{}", if head == 1 { "\n" } else { "" }, body.replace('K', &key));
            // `FAKEVALUE` has a K too: put it back.
            let text = text.replace(&format!("FA{key}EVALUE"), "FAKEVALUE");
            let place = if *on_line { format!("line {}, key {key}: ", head + line) } else { format!("line {}: ", head + line) };
            let got = load_error(&text).unwrap_or_else(|| "loaded".into());
            if !(got.starts_with(&place) && got.contains(want)) {
                wrong.push(format!("{table} {key}, {kind}: {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The value in quotes is a wrong type, a wrong enum value, a wrong address, a value that the
/// validation refuses, or a valid text. Each error names the key.
#[test]
fn a_wrong_value_of_any_key_gives_a_fixed_text() {
    let mut loaded = BTreeSet::new();
    for (table, key) in listed() {
        for value in [format!("\"{VALUE} \\u0001, expected `{VALUE}`\""), format!("[\"{VALUE} {VALUE}\"]")] {
            let name = if table == "[[interfaces]]" && key != "name" { "name = \"w\"\n" } else { "" };
            let text = format!("{table}\n{name}{key} = {value}\n");
            match load_error(&text) {
                None => drop(loaded.insert(key.clone())),
                Some(e) => assert!(e.starts_with(&format!("line {}", text.lines().count())) && e.contains(&key), "{text}: {e}"),
            }
        }
    }
    let free = ["bearer_token", "data_dir", "dns_name", "file", "label", "nvd_api_key", "point"].map(String::from);
    assert_eq!(loaded, BTreeSet::from(free), "the keys that take any text");
}

#[test]
fn the_error_says_what_to_correct() {
    let rows: &[(&str, &str)] = &[
        (
            "profile = \"FAKEVALUE-1\"",
            "line 1, key profile: the value is not permitted; the permitted values are light, standard, detailed",
        ),
        (
            "[web]\nview = \"open\"\n[site]\nlabel = 'x'\n[web.token]",
            "line 5, key web.token: wrong type of value; it must be a text in quotes",
        ),
        ("\n\nprofile = 5", "line 3, key profile: wrong type of value; it must be a text in quotes"),
        ("[web]\nview = 5", "line 2, key view: wrong type of value; it must be a text in quotes"),
        ("[web]\ntoken = 12345678901234567890123", "line 2, key token: the value is outside its limits: the number is too large"),
        ("[web]\ntoken = 1234567890123456", "line 2, key token: wrong type of value; it must be a text in quotes"),
        ("[web]\nenabled = \"FAKEVALUE-1\"", "line 2, key enabled: wrong type of value; it must be true or false, without quotes"),
        ("[intervals]\ndns_s = -5", "line 2, key dns_s: the value is outside its limits; it must be a whole number, 0 or more"),
        ("[intervals]\ndns_s = 90000", "line 2: intervals.dns_s must be <= 86400"),
        ("[targets]\ngateway = \"FAKEVALUE-1\"", "line 2, key gateway: the value is not an IP address"),
        ("[targets]\ninternet = [\n  \"192.0.2.1\",\n  \"FAKEVALUE-1\",\n]", "line 4: the value is not an IP address"),
        ("[[interfaces]]\nrole = \"wifi\"", "line 1, key interfaces: the key name is missing"),
        ("[[interfaces]]\nname = \"a\"\n[[interfaces]]\nname = \"FAKEVALUE-1-FAKEVALUE-1\"", "line 4: interfaces[1].name must be 1 to 15"),
        (
            "[[interfaces]]\nname = \"FAKEVALUE-1\"\n[[interfaces]]\nname = \"FAKEVALUE-1\"",
            "line 4: interfaces[1].name is the name of an earlier",
        ),
        // A key of another table; a dotted key; an inline table.
        (
            "[web]\nbearer_token = \"FAKEVALUE-1\"",
            "line 2, key bearer_token: unknown key; the keys of this table are enabled, listen, token, view",
        ),
        (
            "[[interfaces]]\nname = \"a\"\n[[interfaces]]\nname = \"b\"\nrole = 5",
            "line 5, key role: wrong type of value; it must be a text in quotes",
        ),
        ("web.view = \"FAKEVALUE-1\"", "line 1, key web.view: the value is not permitted; the permitted values are token, open"),
        ("web.token = FAKEVALUE-1", "line 1, key web.token: the value is not valid"),
        ("web.FAKEVALUE-1 = 1", "line 1: unknown key"),
        ("web = { token = 5 }", "line 1, key web: wrong type of value; it must be a text in quotes"),
        ("web = { token = \"FAKEVALUE-1\" }", "line 1: web.token must be at least 16 characters"),
        ("web = \"FAKEVALUE-1\"", "line 1, key web: wrong type of value; it must be a table"),
        ("[web]\n[web]", "line 2, key web: duplicate key"),
        ("[evidence]\nlevel = \"deep\"", "line 2, key level: evidence.level = \"deep\" is not allowed"),
        // Accepted today: a table that is not a table, and a date as a text. They must not take the
        // line of the real error.
        ("intervals = 5\n[web]\nenabled = 1", "line 3, key enabled: wrong type"),
        ("[router]\nnvd_api_key = 2026-01-01\n[web]\nview = \"FAKEVALUE-1\"", "line 4, key view: the value is not permitted"),
        // Validation: the key that is not in the file gives the line of its table, or no line.
        ("# x\n[alerts]\nenabled = true", "line 2: alerts.webhook_url must be set"),
        ("[alerts]\nwebhook_url = \"https://FAKEVALUE-1@example.com/FAKEVALUE-1\"", "line 2: alerts.webhook_url: invalid host"),
        ("[alerts]\nwebhook_url = \"FAKEVALUE-1\"", "line 2: alerts.webhook_url: webhook_url must start with"),
        ("[router]\nupnp_url = \"http://192.0.2.1:FAKEVALUE-1/\"", "line 2: router.upnp_url: the port in"),
        ("[router]\nupnp_url = \"http://192.0.2.1/FAKEVALUE-1 x\"", "line 2: router.upnp_url: the router URL has a space"),
        ("[router]\nupnp_url = \"http://FAKEVALUE-1@192.0.2.1/\"", "line 2: router.upnp_url: the router URL has no valid host"),
        ("[router]\nupnp_url = \"http://:80/FAKEVALUE-1\"", "line 2: router.upnp_url: the router URL has no host"),
        ("[speed]\ninterval_min = 360\npeak_interval_min = 0", "line 3: speed.peak_interval_min must be 1..=10080"),
        ("[speed]\ninterval_min = 0", "line 2: speed.interval_min must be 1..=10080"),
        // Inside a multi-line text the start of the line is no key; after it, it is one.
        ("[web]\ntoken = \"\"\"\nview = FAKEVALUE-1\u{1}\n\"\"\"", "line 3: a character between the quotes"),
        ("[web]\ntoken = '''\nx\n'''\nview = \"FAKEVALUE-1\"", "line 5, key view: the value is not permitted"),
        ("[speed]\nurls = [\"http://192.0.2.1/\", \"FAKEVALUE-1\"]", "line 2: speed.urls[1] must start with http://"),
        ("[speed]\npeak_start = \"FAKEVALUE-1\"", "line 2: speed.peak_start: the time must be HH:MM"),
        ("[speed]\npeak_end = \"25:00\"", "line 2: speed.peak_end: the time must be from 00:00 to 23:59"),
        ("[advisor]\naccept = [\"FAKEVALUE-1\"]", "line 2: advisor.accept[0] is not an acceptable risk code"),
        ("[storage.retention]\nmax_bytes = 77", "line 1: storage.retention is outside its limits; fix: set storage.retention.max_bytes"),
    ];
    each_error_starts_with(rows);
}

/// Task 0815, review of 0804: a table in the wrong form, and the line of the error when the file has
/// another value that only a direct read refuses.
#[test]
fn the_error_of_a_table_and_of_a_second_value_is_sure() {
    let rows: &[(&str, &str)] = &[
        // A table in place of one of the permitted words.
        ("[web]\nview = { open = 1 }", "line 2, key view: wrong type of value; it must be a text in quotes"),
        ("[web]\nview = { open = 1, FAKEVALUE-1 = 1 }", "line 2, key view: wrong type of value; it must be a text in quotes"),
        ("[web]\nview = {}", "line 2, key view: wrong type of value; it must be a text in quotes"),
        // The wrong number of brackets.
        ("[[web]]\nview = \"open\"", "line 1, key web: this table is in the file one time only: write [web], not [[web]]"),
        (
            "[[storage.retention]]\nmax_bytes = 1",
            "line 1, key storage.retention: this is no list of tables: a table is written [storage.retention], a value",
        ),
        ("[interfaces]\nname = \"FAKEVALUE-1\"", "line 1, key interfaces: this table is one of a list: write [[interfaces]], not"),
        // The same kind of error, or another one, at a value that loads: the line is of the real error,
        // or there is no line.
        (
            "[router]\nnvd_api_key = 2026-01-01\n[web]\nFAKEVALUE-1 = 5",
            "unknown key; the keys of this table are enabled, listen, token, view",
        ),
        ("[router]\nnvd_api_key = 2026-01-01\n[web]\ntoken = 5", "line 4, key token: wrong type of value; it must be a text in quotes"),
        (
            "[alerts]\nbearer_token = 2026-01-01\n[[interfaces]]\nname = \"a\"\n[[interfaces]]\nname = 5",
            "wrong type of value; it must be a text in quotes",
        ),
        // Only the second table has the key; both tables have it, and the first value loads.
        (
            "[alerts]\nbearer_token = 2026-01-01\n[[interfaces]]\nname = \"a\"\n[[interfaces]]\nname = \"b\"\nrole = \"FAKEVALUE-1\"",
            "line 7, key role: the value is not permitted; the permitted values are wifi",
        ),
        (
            "data_dir = 2026-01-01\n[[interfaces]]\nname = \"a\"\n[[interfaces]]\nname = \"b\"\nrole = \"FAKEVALUE-1\"",
            "line 6, key role: the value is not permitted; the permitted values are wifi",
        ),
        ("[[interfaces]]\nname = 2026-01-01\n[[interfaces]]\nname = 5", "wrong type of value; it must be a text in quotes"),
        // The same message for a table and for a list of values: the text is correct for both.
        (
            "[[advisor]]\naccept = [\"FAKEVALUE-1\"]",
            "line 1, key advisor: this table is in the file one time only: write [advisor], not [[advisor]]",
        ),
        (
            "[[targets.internet]]\nname = \"FAKEVALUE-1\"",
            "line 1, key targets.internet: this is no list of tables: a table is written [targets.internet], a value internet = ...",
        ),
        (
            "[advisor.accept]\nname = \"FAKEVALUE-1\"",
            "line 1, key advisor.accept: wrong form of a table name: a list of tables has [[ ]], a table has [ ]",
        ),
        (
            "[web]\ntoken = 99999999999999999999999999999999999999999999999999",
            "line 2, key token: the value is outside its limits: the number is too large",
        ),
    ];
    each_error_starts_with(rows);
}

/// (file, start of its error)
fn each_error_starts_with(rows: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (text, want) in rows {
        let got = load_error(text).unwrap_or_else(|| "loaded".into());
        if !got.starts_with(want) {
            wrong.push(format!("{text:?}\n  got  {got}\n  want {want}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The parser gives no position: a fixed text without a line.
#[test]
fn without_a_position_the_error_is_the_fixed_text() {
    let format = crate::toml_text::Format { keys: KEYS, values: VALUES, unknown: None, missing: None };
    let text = format!("[web]\ntoken = {VALUE}\n");
    let got = crate::toml_text::describe(&text, None, &format!("invalid type: string \"{VALUE}\", expected a boolean"), &format);
    assert_eq!(got, "wrong type of value; it must be true or false, without quotes");
    let msg = format!("unknown variant `x`, expected one of `token`, `{VALUE}`, `open`");
    let got = crate::toml_text::describe(&text, None, &msg, &format);
    assert_eq!(got, "the value is not permitted; the permitted values are token, open");
    let msg = format!("unknown field `x`, expected one of `token`, `{VALUE}`, `view`");
    let got = crate::toml_text::describe(&text, None, &msg, &format);
    assert_eq!(got, "unknown key; the keys of this table are token, view");
    let got = crate::toml_text::describe(&text, Some(9999), VALUE, &format);
    assert_eq!(got, "line 2, key token: not valid TOML: check the quotes, the brackets and the = sign");
}

/// `from_toml` has its own callers: each of its steps gives the same kind of error.
#[test]
fn from_toml_gives_the_same_error_without_the_file_name() {
    for text in ["token = \"FAKEVALUE-1", "profile = \"FAKEVALUE-1\"", "[web]\nview = \"FAKEVALUE-1\"", "intervals.FAKEVALUE-1 = 1"] {
        let e = Config::from_toml(text).unwrap_err();
        assert_eq!(Some(e.to_string()), load_error(text));
        assert!(!format!("{e:#} {e:?}").contains("FAKEVALUE"), "{e:?}");
    }
}

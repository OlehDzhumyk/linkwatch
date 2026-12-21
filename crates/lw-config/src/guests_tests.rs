//! The key file (docs/design/home-mode.md §4, ADR 0021). What the reader does with an entry:
//!
//! | version | kind | keys of the entry | result |
//! |---|---|---|---|
//! | 1 | `view` | the keys of version 1 | `view`, ends 90 days after the import |
//! | 1 | another kind | any | bad file |
//! | 1 | `view` | a key of version 2, or an unknown key | bad file |
//! | 2 | `host`, `full`, `view` | the keys of version 2 | the same kind |
//! | 2 | another kind | any | bad file |
//! | 2 | any | an unknown key, or a required key is missing | bad file |
//! | another, or none | any | any | bad file |

use super::guests::{self, Guest, GuestsFile, GuestsRead, Kind, MAX_HOST_KEYS, MAX_OTHER_KEYS};
use chrono::{DateTime, Utc};

const OWNER: &str = "0123456789abcdef";
const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// Files as version 1.1.1 and this version write them. A later reader must still take them.
const V1: &str = include_str!("../../../testdata/compat/web-guests-v1.toml");
const V2: &str = include_str!("../../../testdata/compat/web-guests-v2.toml");
/// A value that no error text may show.
const PASTED: &str = "pasted-secret-0123456789";

fn now() -> DateTime<Utc> {
    "2026-12-21T10:00:00Z".parse().unwrap()
}

fn parse(text: &str) -> Result<GuestsFile, String> {
    guests::parse(text, now())
}

/// `V1` or `V2` with one replacement, which must change it.
fn with(text: &str, from: &str, to: &str) -> String {
    let out = text.replacen(from, to, 1);
    assert_ne!(out, text, "nothing to replace: {from}");
    out
}

/// A file of `version` with one entry of `kind`, with the keys of `keys_of` and the line `extra`.
fn one(version: &str, kind: &str, keys_of: u8, extra: &str) -> String {
    let (top, entry) = match keys_of {
        1 => ("", ""),
        _ => ("old_cookies_ended = false\n", "expires = \"2027-03-20T18:00:00Z\"\n"),
    };
    format!(
        "version = {version}\nowner = \"{OWNER}\"\n{top}\n[[credential]]\nname = \"phone\"\nkind = \"{kind}\"\n\
         secret_sha256 = \"{HASH}\"\ncreated = \"2026-12-20T18:00:00Z\"\n{entry}made_by = \"scan\"\n{extra}"
    )
}

/// A key `name` with its own hash.
fn key(name: &str, kind: Kind, n: usize) -> Guest {
    Guest {
        name: name.into(),
        kind,
        secret_sha256: format!("{n:064x}"),
        created: "2026-12-20T18:00:00Z".into(),
        expires: "2027-03-20T18:00:00Z".into(),
        last_used: None,
        made_by: "command".into(),
        label: None,
        approved_by: None,
    }
}

fn approved(name: &str, by: &str, n: usize) -> Guest {
    Guest { approved_by: Some(by.into()), ..key(name, Kind::View, n) }
}

fn list(guests: Vec<Guest>) -> GuestsFile {
    GuestsFile { owner: OWNER.into(), old_cookie_until: None, old_cookies_ended: false, guests }
}

/// `host`, `full` and `view` keys of the given counts.
fn counts(host: usize, full: usize, view: usize) -> GuestsFile {
    let kinds = [(Kind::Host, host), (Kind::Full, full), (Kind::View, view)];
    let kinds = kinds.into_iter().flat_map(|(k, n)| std::iter::repeat_n(k, n));
    list(kinds.enumerate().map(|(i, k)| key(&format!("key-{i}"), k, i)).collect())
}

/// The table at the top of this file: version, kind, keys of the entry -> the kind, or a bad file.
#[test]
fn only_a_known_version_kind_and_key_gives_a_key() {
    let unknown = format!("secret = \"{PASTED}\"\n");
    let expires = "expires = \"2027-03-20T18:00:00Z\"\n";
    let approved_by = "approved_by = \"phone\"\n";
    // (version, kind, keys of version, one more line) -> kind
    let rows = [
        ("1", "view", 1, "", Some(Kind::View)),
        ("1", "full", 1, "", None),
        ("1", "host", 1, "", None),
        ("1", "owner", 1, "", None),
        ("1", "view", 1, expires, None),
        ("1", "view", 1, approved_by, None),
        ("1", "view", 1, unknown.as_str(), None),
        ("1", "view", 2, "", None),
        ("1", "full", 2, "", None),
        ("2", "host", 2, "", Some(Kind::Host)),
        ("2", "full", 2, "", Some(Kind::Full)),
        ("2", "view", 2, "", Some(Kind::View)),
        ("2", "owner", 2, "", None),
        ("2", "View", 2, "", None),
        ("2", PASTED, 2, "", None),
        ("2", "host", 2, unknown.as_str(), None),
        ("2", "full", 2, unknown.as_str(), None),
        ("2", "view", 2, unknown.as_str(), None),
        ("2", "view", 1, "", None),
        ("2", "full", 1, "", None),
        ("0", "view", 1, "", None),
        ("3", "view", 2, "", None),
        ("\"2\"", "view", 2, "", None),
        ("2.0", "view", 2, "", None),
        ("48151623", "view", 2, "", None),
    ];
    for (version, kind, keys_of, extra, want) in rows {
        let case = format!("version {version}, kind {kind}, keys of version {keys_of}, {extra:?}");
        let got = parse(&one(version, kind, keys_of, extra));
        assert_eq!(got.as_ref().ok().map(|f| f.guests[0].kind), want, "{case}: {got:?}");
        if let Err(why) = got {
            assert!(!why.contains(PASTED) && !why.contains("48151623") && !why.contains("owner\""), "{case}: a value in {why:?}");
        }
    }
}

/// Every other broken value of a version 2 file makes the whole file bad, and the reason shows no
/// value of it.
#[test]
fn a_broken_version_2_file_is_bad_and_the_reason_holds_no_value() {
    parse(V2).unwrap();
    let c_hash = "c".repeat(64);
    let rows = [
        ("no version", with(V2, "version = 2\n", "")),
        ("unknown top key", with(V2, "version = 2\n", &format!("version = 2\nsecret = \"{PASTED}\"\n"))),
        ("unknown key as the name", with(V2, "version = 2\n", &format!("version = 2\n{PASTED} = 1\n"))),
        ("no old_cookies_ended", with(V2, "old_cookies_ended = true\n", "")),
        ("old_cookies_ended is a text", with(V2, "ended = true", &format!("ended = \"{PASTED}\""))),
        ("old_cookie_until", with(V2, "until = \"2027-03-21T10:00:00Z\"", &format!("until = \"{PASTED}\""))),
        ("owner", with(V2, OWNER, PASTED)),
        ("a plain key in place of the hash", with(V2, &c_hash, PASTED)),
        ("one hash for two kinds", with(V2, &c_hash, &"b".repeat(64))),
        ("a used name", with(V2, "name = \"tablet\"", "name = \"laptop\"")),
        ("name", with(V2, "name = \"tablet\"", "name = \"Pasted Secret\"")),
        ("created", with(V2, "created = \"2026-12-21T10:02:00Z\"", &format!("created = \"{PASTED}\""))),
        ("expires without a zone", with(V2, "expires = \"2027-03-21T10:02:00Z\"", "expires = \"2027-03-21T10:02:00\"")),
        ("expires on no day", with(V2, "expires = \"2027-03-21T10:02:00Z\"", "expires = \"2027-02-30T10:02:00Z\"")),
        ("last_used", with(V2, "last_used = \"2026-12-22\"", &format!("last_used = \"{PASTED}\""))),
        ("made_by", with(V2, "made_by = \"scan\"", &format!("made_by = \"{PASTED}\""))),
        ("a raw user agent as the label", with(V2, "Chrome, Android", &format!("Mozilla/5.0 (X11; Linux x86_64) {PASTED}"))),
        ("an unknown approver", with(V2, "approved_by = \"laptop\"", &format!("approved_by = \"{PASTED}\""))),
        ("a host key as the approver", with(V2, "approved_by = \"laptop\"", "approved_by = \"desk\"")),
        ("a full key with an approver", with(V2, "kind = \"view\"", "kind = \"full\"")),
        ("no TOML", format!("version = 2\n{PASTED}")),
    ];
    for (case, text) in rows {
        let why = parse(&text).expect_err(case);
        for value in [PASTED, "Pasted", "laptop", "desk", "tablet", "2027", OWNER, "bbbb", "cccc", "Mozilla"] {
            assert!(!why.contains(value), "{case}: the reason holds {value:?}: {why}");
        }
    }
}

/// The file of version 1.1.1: each entry becomes `view` and ends 90 days after the import; the
/// next write makes version 2 with the same end date.
#[test]
fn a_version_1_file_is_imported_as_view_keys_with_an_end_date() {
    let f = parse(V1).unwrap();
    assert_eq!((f.old_cookie_until.as_deref(), f.old_cookies_ended), (None, false));
    let got: Vec<_> = f.guests.iter().map(|g| (g.name.as_str(), g.kind, g.created.as_str(), g.made_by.as_str())).collect();
    assert_eq!(
        got,
        [("tablet", Kind::View, "2026-12-20T18:00:00Z", "scan"), ("guest-k7mq", Kind::View, "2026-12-21T10:00:00Z", "command")]
    );
    assert!(f.guests.iter().all(|g| g.expires == "2027-03-21T10:00:00Z"), "{f:?}");
    let text = guests::render(&f);
    assert!(text.contains("\nversion = 2\n"), "{text}");
    let later = now() + chrono::TimeDelta::days(30);
    assert_eq!(guests::parse(&text, later), Ok(f), "a second read moved the end date");
}

/// The text of version 2 is frozen: a file that this version wrote reads and writes the same.
#[test]
fn a_version_2_file_reads_and_writes_the_same_text() {
    assert_eq!(guests::render(&parse(V2).unwrap()), V2);
}

/// 4 host keys and 36 others are the most; one more of either is refused by the reader and the writer.
#[test]
fn a_5th_host_key_and_a_37th_other_key_are_refused() {
    assert_eq!((MAX_HOST_KEYS, MAX_OTHER_KEYS), (4, 36));
    for (host, full, view, ok) in
        [(4, 20, 16, true), (4, 0, 36, true), (5, 0, 0, false), (0, 0, 37, false), (0, 37, 0, false), (0, 1, 36, false)]
    {
        let f = counts(host, full, view);
        assert_eq!(guests::validate(&f).is_ok(), ok, "{host} host, {full} full, {view} view");
        assert_eq!(parse(&guests::render(&f)).is_ok(), ok, "{host} host, {full} full, {view} view: the reader");
    }
}

/// The end of a `full` key ends the keys that it approved, and nothing else.
#[test]
fn without_full_removes_the_key_and_the_keys_it_approved() {
    let f = list(vec![
        key("desk", Kind::Host, 1),
        key("laptop", Kind::Full, 2),
        key("phone", Kind::Full, 3),
        approved("by-laptop", "laptop", 4),
        approved("by-phone", "phone", 5),
        key("by-host", Kind::View, 6),
    ]);
    guests::validate(&f).unwrap();
    // (name) -> the names that stay
    let rows: [(&str, &[&str]); 5] = [
        ("laptop", &["desk", "phone", "by-phone", "by-host"]),
        ("phone", &["desk", "laptop", "by-laptop", "by-host"]),
        ("desk", &["desk", "laptop", "phone", "by-laptop", "by-phone", "by-host"]),
        ("by-host", &["desk", "laptop", "phone", "by-laptop", "by-phone", "by-host"]),
        ("nobody", &["desk", "laptop", "phone", "by-laptop", "by-phone", "by-host"]),
    ];
    for (name, want) in rows {
        let out = guests::without_full(&f, name);
        assert_eq!(out.guests.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), want, "without {name}");
        guests::validate(&out).unwrap();
    }
}

/// The writer refuses a list that the reader calls bad, and the last good file stays.
#[test]
fn a_refused_write_keeps_the_last_good_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = guests::path(dir.path());
    let good = counts(1, 1, 1);
    guests::write(&path, &good).unwrap();
    let mut used_name = counts(0, 0, 2);
    used_name.guests[1].name = used_name.guests[0].name.clone();
    for bad in [counts(0, 0, MAX_OTHER_KEYS + 1), used_name, list(vec![approved("a", "gone", 1)])] {
        assert!(guests::write(&path, &bad).is_err(), "{bad:?}");
    }
    assert_eq!(guests::read(&path), GuestsRead::Good(good));
}

/// G8: the written file holds the hash fields only, with mode 0600, and reads back the same.
#[test]
fn the_written_file_holds_only_hashes_and_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = guests::path(dir.path());
    assert_eq!(guests::read(&path), GuestsRead::Missing);
    let f = parse(V2).unwrap();
    guests::write(&path, &f).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!("secret_sha256 = \"{HASH}\"")), "{text}");
    assert!(!text.lines().any(|l| l.starts_with("secret =")), "{text}");
    assert_eq!(guests::read(&path), GuestsRead::Good(f));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o622)).unwrap();
        assert!(matches!(guests::read(&path), GuestsRead::Bad(m) if m.contains("other users can change")));
    }
}

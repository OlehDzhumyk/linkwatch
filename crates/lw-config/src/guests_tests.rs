//! The guests file (task 0443 step 3, docs/design/web-pairing.md §9, §12 rows G7-G9): the reader
//! never makes an owner, and the writer writes only hashes.

use super::guests::{self, Guest, GuestsFile, GuestsRead, MAX_GUESTS};

const OWNER: &str = "0123456789abcdef";
const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const CREATED: &str = "2026-12-20T18:00:00Z";

fn entry(name: &str, kind: &str) -> String {
    format!(
        "[[credential]]\nname = \"{name}\"\nkind = \"{kind}\"\nsecret_sha256 = \"{HASH}\"\ncreated = \"{CREATED}\"\nmade_by = \"scan\"\n"
    )
}

fn file(version: &str, entries: &str) -> String {
    format!("# comment\nversion = {version}\nowner = \"{OWNER}\"\n\n{entries}")
}

fn list(n: usize) -> GuestsFile {
    let guests = (0..n).map(|i| Guest::view(&format!("guest-{i}"), HASH, CREATED, "command")).collect();
    GuestsFile { owner: OWNER.into(), guests }
}

/// G7: a file that could widen access is bad as a whole, and the reason never quotes a value.
#[test]
fn a_file_that_could_make_an_owner_is_bad() {
    let good = guests::parse(&file("1", &entry("guest-k7mq", "view"))).unwrap();
    assert_eq!(good.guests.len(), 1);
    assert_eq!(good.guests[0].kind, "view");
    let rows = [
        ("kind owner", file("1", &entry("guest-k7mq", "owner"))),
        ("kind api", file("1", &entry("guest-k7mq", "api"))),
        ("unknown key in an entry", file("1", &format!("{}secret = \"pasted-secret-0123456789\"\n", entry("g", "view")))),
        ("unknown top key", format!("{}secret = \"pasted-secret-0123456789\"\n", file("1", ""))),
        ("version 2", file("2", &entry("guest-k7mq", "view"))),
        ("version missing", format!("owner = \"{OWNER}\"\n")),
        ("plain secret in place of the hash", file("1", &entry("g", "view").replace(HASH, "pasted-secret-0123456789"))),
        ("owner not hex", file("1", "").replace(OWNER, "not-a-fingerprint")),
        ("duplicate name", file("1", &format!("{}{}", entry("a", "view"), entry("a", "view")))),
    ];
    for (case, text) in rows {
        let err = guests::parse(&text).err().unwrap_or_else(|| panic!("{case}: accepted"));
        assert!(!err.contains("pasted-secret"), "{case}: the reason quotes a value: {err}");
    }
}

/// G9: a 21st guest and a duplicate name are refused by the writer, so no file can hold them.
#[test]
fn the_writer_refuses_a_21st_guest_and_a_duplicate_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = guests::path(dir.path());
    guests::write(&path, &list(MAX_GUESTS)).unwrap();
    assert!(guests::write(&path, &list(MAX_GUESTS + 1)).is_err());
    let mut dup = list(2);
    dup.guests[1].name = dup.guests[0].name.clone();
    assert!(guests::write(&path, &dup).is_err());
    let mut owner = list(1);
    owner.guests[0].kind = "owner".into();
    assert!(guests::write(&path, &owner).is_err(), "the writer made an owner entry");
    // The last good write stays.
    assert!(matches!(guests::read(&path), GuestsRead::Good(f) if f.guests.len() == MAX_GUESTS));
}

/// G8: the written file holds the hash fields only, with mode 0600, and reads back the same.
#[test]
fn the_written_file_holds_only_hashes_and_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = guests::path(dir.path());
    assert_eq!(guests::read(&path), GuestsRead::Missing);
    let f = list(2);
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

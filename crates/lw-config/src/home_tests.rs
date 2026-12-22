//! The record of the home network (docs/design/home-mode.md §6): a file is read as a whole or not at
//! all, and no error text holds a value from it.

use super::home::{self, HomeRead};
use lw_model::{HomeRecord, MAX_DECLINED, MAX_HOME_SSIDS};

/// A file as the first version of the record writes it. A later reader must still take it.
const V1: &str = include_str!("../../../testdata/compat/web-home-v1.toml");
const MAC: &str = "00:00:5e:00:53:01";
/// The values of `V1` and of the bad rows that no error text may show.
const PRIVATE: [&str; 7] = ["TestNet", "00:00:5e", "00-00-5E", "0123456789abcdef", "dddddddd", "2026-12-22", "pasted-secret"];

fn record() -> HomeRecord {
    HomeRecord {
        enabled: true,
        gateway_mac: Some(MAC.into()),
        ssids: vec!["TestNet".into(), "TestNet 5 \"GHz\"".into()],
        confirmed: Some("2026-12-22".into()),
        everyone_for: Some("0123456789abcdef".into()),
        declined: vec!["d".repeat(64)],
    }
}

/// `V1` with one replacement, which must change it.
fn with(from: &str, to: &str) -> String {
    let out = V1.replacen(from, to, 1);
    assert_ne!(out, V1, "nothing to replace: {from}");
    out
}

#[test]
fn the_file_reads_and_writes_the_same_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = home::path(dir.path());
    assert_eq!(home::read(&path), HomeRead::Missing);
    assert!(home::parse(V1) == Ok(record()), "each key of the file");
    home::write(&path, &record()).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), V1);
    // A record that holds declined networks alone, and one without the choice "everyone".
    let declined = HomeRecord { declined: vec!["e".repeat(64)], ..HomeRecord::default() };
    for r in [declined, HomeRecord { everyone_for: None, ..record() }, record().turned_off()] {
        home::write(&path, &r).unwrap();
        assert!(home::read(&path) == HomeRead::Good(r));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o622)).unwrap();
        assert!(matches!(home::read(&path), HomeRead::Bad(m) if m.contains("other users can change")));
    }
}

/// Each bad file gives a reason with its cause and without a value; the reader gives no record.
#[test]
fn a_bad_file_is_bad_as_a_whole_and_the_reason_holds_no_value() {
    let long_ssid = format!("ssids = [\"{}\"", "TestNet".repeat(14));
    let five = "ssids = [\"TestNet\", \"TestNet\", \"TestNet\", \"TestNet\", \"TestNet\"]";
    let ssids = "ssids = [\"TestNet\", 'TestNet 5 \"GHz\"']";
    let rows = [
        ("empty", String::new(), "version is missing"),
        ("a comment only", "# TestNet\n".into(), "version is missing"),
        ("future version", with("version = 1", "version = 2"), "not supported"),
        ("version as text", with("version = 1", "version = \"1\""), "not supported"),
        ("cut in the middle", V1[..V1.len() / 2].into(), "not valid TOML"),
        ("not TOML", "TestNet = = 00:00:5e:00:53:01".into(), "not valid TOML"),
        ("unknown key", with("enabled", "pasted-secret = 1\nenabled"), "unknown key"),
        ("key twice", with("enabled = true", "enabled = true\nenabled = true"), "duplicate key"),
        ("no enabled", with("enabled = true\n", ""), "a key is missing"),
        ("MAC of another type", with("\"00:00:5e:00:53:01\"", "[\"00:00:5e:00:53:01\"]"), "not valid TOML"),
        ("on without a MAC", with("gateway_mac = \"00:00:5e:00:53:01\"\n", ""), "needs gateway_mac"),
        ("on without a date", with("confirmed = \"2026-12-22\"\n", ""), "and confirmed"),
        ("MAC too short", with(":53:01", ":53"), "gateway_mac must be"),
        ("MAC of an incomplete ARP entry", with(MAC, "00:00:00:00:00:00"), "gateway_mac must be"),
        ("MAC that macOS gives in place of the real one", with(MAC, "02:00:00:00:00:00"), "gateway_mac must be"),
        ("too many SSIDs", with(ssids, five), "at most 4 ssids; the file has 5"),
        ("empty SSID", with("\"TestNet\"", "\"\""), "each of ssids"),
        ("SSID too long", with("ssids = [\"TestNet\"", &long_ssid), "each of ssids"),
        ("not a date", with("2026-12-22", "2026-12-22T00:00"), "confirmed must be a date"),
        ("owner too short", with("\"0123456789abcdef\"", "\"0123456789abcde\""), "everyone_for must be"),
        ("owner in capitals", with("0123456789abcdef", "0123456789ABCDEF"), "everyone_for must be"),
        ("everyone while off", with("enabled = true", "enabled = false"), "everyone_for needs"),
        ("declined is no hash", with("\"dddd", "\""), "each of declined"),
        ("larger than the limit", format!("{V1}# {}", "TestNet ".repeat(2048)), "is larger than"),
    ];
    let dir = tempfile::tempdir().unwrap();
    let path = home::path(dir.path());
    for (case, text, cause) in rows {
        std::fs::write(&path, text).unwrap();
        let read = home::read(&path);
        let HomeRead::Bad(why) = &read else { panic!("{case}: the file is not bad") };
        assert!(why.contains(cause), "{case}: {why}");
        for private in PRIVATE {
            assert!(!format!("{why} {read:?}").contains(private), "{case}: the reason holds {private}");
        }
    }
}

/// The writer refuses what the reader calls bad, and the last good file stays.
#[test]
fn a_refused_write_keeps_the_last_good_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = home::path(dir.path());
    home::write(&path, &record()).unwrap();
    let full = HomeRecord { ssids: vec!["TestNet".into(); MAX_HOME_SSIDS], declined: vec!["d".repeat(64); MAX_DECLINED], ..record() };
    let bad = [
        HomeRecord { ssids: vec!["TestNet".into(); MAX_HOME_SSIDS + 1], ..record() },
        HomeRecord { declined: vec!["d".repeat(64); MAX_DECLINED + 1], ..record() },
        HomeRecord { gateway_mac: None, ..record() },
        HomeRecord { gateway_mac: Some("02:00:00:00:00:00".into()), ..record() },
    ];
    for r in bad {
        let why = home::write(&path, &r).unwrap_err();
        assert!(PRIVATE.iter().all(|p| !why.contains(p)), "{why}");
    }
    assert!(home::read(&path) == HomeRead::Good(record()));
    home::write(&path, &full).unwrap();
    assert!(home::read(&path) == HomeRead::Good(full), "the limits themselves are allowed");
}

/// A crash between the temporary file and the rename: the old record counts, and the next write
/// goes through and leaves no temporary file.
#[test]
fn a_crash_before_the_rename_keeps_the_old_record() {
    let dir = tempfile::tempdir().unwrap();
    let path = home::path(dir.path());
    home::write(&path, &record()).unwrap();
    let new = record().turned_on("00:00:5e:00:53:02".into(), vec!["TestNet".into()], "2026-12-23".into());
    std::fs::write(dir.path().join(".web-home.toml.new"), "version = 1\nenabled = tr").unwrap();
    assert!(home::read(&path) == HomeRead::Good(record()));
    home::write(&path, &new).unwrap();
    assert!(home::read(&path) == HomeRead::Good(new));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "only the record");
}

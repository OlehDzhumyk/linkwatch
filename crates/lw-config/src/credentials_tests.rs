//! Tests of the web token file and of the listen and token resolution (task 0440,
//! docs/design/web-token.md §3, §4, §8).

use super::credentials::{self, FileToken, Secret};
use super::{Config, TokenSource, Web};
use std::net::SocketAddr;

const SECRET: &str = "abcdefghijklmnopqrstuvwxyz";
const CREATED: &str = "2026-12-08T10:00:00Z";

fn v1(credential: &str) -> String {
    format!("# comment\nversion = 1\n\n[[credential]]\n{credential}\n")
}

fn owner() -> String {
    format!("name = \"owner\"\nkind = \"owner\"\nsecret = \"{SECRET}\"\ncreated = \"{CREATED}\"")
}

fn good() -> FileToken {
    FileToken::Good(Secret::new(SECRET.into()))
}

fn bad() -> FileToken {
    FileToken::Bad("version = 2 is not supported".into())
}

fn addr(s: &str) -> SocketAddr {
    s.parse().unwrap()
}

#[test]
fn listen_and_token_source_follow_the_spec_table() {
    let cfg_token = Some("config-token-0123456789".to_string());
    // (case, listen in the config, config token, token file) -> (listen, source)
    let rows = [
        // §4 row 1: first install (file made, packaged config without `listen`).
        ("first install", None, None, good(), "0.0.0.0:8080", TokenSource::File),
        // §4 row 2: an explicit `listen` stays, with any token source.
        ("explicit listen, file", Some("127.0.0.1:9000"), None, good(), "127.0.0.1:9000", TokenSource::File),
        ("explicit listen, no token", Some("0.0.0.0:8080"), None, FileToken::Missing, "0.0.0.0:8080", TokenSource::None),
        // §4 row 3: upgrade from 0.x, unmodified config: no file, loopback as before.
        ("0.x unmodified", None, None, FileToken::Missing, "127.0.0.1:8080", TokenSource::None),
        // §4 row 4: upgrade from 0.x with a config token and no `listen`.
        ("0.x config token", None, cfg_token.clone(), FileToken::Missing, "127.0.0.1:8080", TokenSource::Config),
        // The config token wins over the file, and the file does not move the listener.
        ("config token and file", None, cfg_token.clone(), good(), "127.0.0.1:8080", TokenSource::Config),
        ("config token and bad file", None, cfg_token, bad(), "127.0.0.1:8080", TokenSource::Config),
        // A broken file does not move the listener and gives no token.
        ("bad file", None, None, bad(), "127.0.0.1:8080", TokenSource::BadFile),
        ("bad file, explicit listen", Some("0.0.0.0:8080"), None, bad(), "0.0.0.0:8080", TokenSource::BadFile),
        // IPv6 is never chosen by default; an explicit IPv6 listen is kept.
        ("IPv6 listen", Some("[::]:8080"), None, good(), "[::]:8080", TokenSource::File),
    ];
    for (case, listen, token, file, want_listen, want_source) in rows {
        let web = Web { listen: listen.map(addr), token, ..Web::default() };
        let plan = web.resolve(&file);
        assert_eq!((plan.listen, plan.source), (addr(want_listen), want_source), "{case}");
    }
}

#[test]
fn listen_is_optional_in_the_config_file() {
    let absent = Config::from_toml("[web]\nenabled = true\n").unwrap();
    assert_eq!(absent.web.listen, None);
    let set = Config::from_toml("[web]\nlisten = \"0.0.0.0:8080\"\n").unwrap();
    assert_eq!(set.web.listen, Some(addr("0.0.0.0:8080")));
}

#[test]
fn a_v1_file_gives_the_owner_secret() {
    let s = credentials::parse(&v1(&owner())).unwrap();
    assert_eq!(s.expose(), SECRET);
}

#[test]
fn a_bad_file_names_the_key_and_never_the_secret() {
    let o = owner();
    let rows: Vec<(&str, String, &str)> = vec![
        ("later version", v1(&o).replace("version = 1", "version = 2"), "version"),
        ("a long number as the version", v1(&o).replace("version = 1", "version = 1234567890123456"), "the version is not supported"),
        ("no version", v1(&o).replace("version = 1\n", ""), "version"),
        ("version as text", v1(&o).replace("version = 1", "version = \"1\""), "version"),
        ("two credentials", format!("{}\n[[credential]]\n{o}\n", v1(&o)), "credential"),
        ("no credential", "version = 1\n".into(), "credential"),
        ("unknown key in the credential", v1(&format!("{o}\nrevoked = true")), "unknown key"),
        ("unknown top key", v1(&o).replace("version = 1", "version = 1\nextra = 1"), "unknown key"),
        // The secret pasted as a key: the message never echoes text before `=` (review f6).
        ("secret as a key", v1(&format!("{o}\n{SECRET} = 1")), "unknown key"),
        ("secret as a top key", v1(&o).replace("version = 1", &format!("version = 1\n{SECRET} = true")), "unknown key"),
        ("secret as a key without a value", v1(&format!("{o}\n{SECRET} =")), "line"),
        ("short secret", v1(&o.replace(SECRET, "abc")), "secret"),
        ("bad name", v1(&o.replace("name = \"owner\"", "name = \"Owner Name\"")), "name"),
        ("bad kind", v1(&o.replace("kind = \"owner\"", "kind = \"viewer\"")), "kind"),
        ("bad created", v1(&o.replace(CREATED, "yesterday")), "created"),
        ("secret not text", v1(&o.replace(&format!("\"{SECRET}\""), "12345678901234567890")), "secret"),
        ("not TOML", format!("version = 1\nsecret = \"{SECRET}\n"), "line"),
    ];
    for (case, text, key) in rows {
        let err = credentials::parse(&text).err().unwrap_or_else(|| panic!("{case}: accepted"));
        assert!(err.contains(key), "{case}: the message names {key:?}: {err}");
        assert!(!err.contains(SECRET) && !err.contains("1234567890"), "{case}: the message shows the secret: {err}");
    }
}

#[test]
fn generated_secrets_are_26_characters_of_base32_and_pass_the_token_rule() {
    let a = credentials::generate().unwrap();
    let b = credentials::generate().unwrap();
    assert_ne!(a.expose(), b.expose());
    for s in [&a, &b] {
        assert_eq!(s.expose().len(), 26);
        assert!(s.expose().bytes().all(|c| matches!(c, b'a'..=b'z' | b'2'..=b'7')), "{}", s.expose());
        let mut cfg = Config::default();
        cfg.web.token = Some(s.expose().into());
        cfg.validate().unwrap();
    }
    assert!(!format!("{a:?}").contains(a.expose()), "Debug never shows the secret");
}

// The test switch of the owner rule exists only with debug assertions (task 0512).
#[cfg(all(unix, debug_assertions))]
#[test]
fn the_reader_checks_presence_mode_and_format() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    assert!(matches!(credentials::read(&path), FileToken::Missing));

    let secret = Secret::new(SECRET.into());
    credentials::write_atomic(&path, &credentials::render(&secret, CREATED), None).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
    match credentials::read(&path) {
        FileToken::Good(s) => assert_eq!(s.expose(), SECRET),
        other => panic!("{other:?}"),
    }

    // Other users can read the file: a bad file, with the fix, without the secret.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    match credentials::read(&path) {
        FileToken::Bad(m) => {
            assert!(m.contains("0640") && !m.contains(SECRET), "{m}");
            assert_eq!(credentials::split_fix(&m).1, Some(format!("sudo chmod 0640 {}", path.display()).as_str()), "{m}");
        }
        other => panic!("{other:?}"),
    }

    // A later format after a downgrade is a bad file, not a token.
    std::fs::write(&path, v1(&owner()).replace("version = 1", "version = 2")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    match credentials::read(&path) {
        FileToken::Bad(m) => assert_eq!(credentials::split_fix(&m), (m.as_str(), None), "bad content has no repair command"),
        other => panic!("{other:?}"),
    }
}

#[cfg(all(unix, debug_assertions))]
#[test]
fn a_new_file_replaces_the_old_one_in_one_rename_and_leaves_no_temporary_file() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    let old = Secret::new(SECRET.into());
    credentials::write_atomic(&path, &credentials::render(&old, CREATED), None).unwrap();
    let old_ino = std::fs::metadata(&path).unwrap().ino();
    // A temporary file of an earlier crash: wider mode, other content. The next write removes it.
    let stale = dir.path().join(".web-credentials.toml.new");
    std::fs::write(&stale, "partial").unwrap();
    std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o644)).unwrap();

    let new = credentials::generate().unwrap();
    credentials::write_atomic(&path, &credentials::render(&new, CREATED), None).unwrap();
    let meta = std::fs::metadata(&path).unwrap();
    assert_ne!(meta.ino(), old_ino, "a new inode: the old file was replaced by a rename, not edited in place");
    assert_eq!(meta.permissions().mode() & 0o777, 0o640);
    assert!(!stale.exists(), "no temporary file stays");
    match credentials::read(&path) {
        FileToken::Good(s) => assert_eq!(s.expose(), new.expose()),
        other => panic!("{other:?}"),
    }
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn a_write_error_keeps_its_kind_and_never_holds_the_text() {
    let dir = tempfile::tempdir().unwrap();
    // The parent is a file: the write fails before any byte of the secret is written.
    let parent = dir.path().join("not-a-dir");
    std::fs::write(&parent, "x").unwrap();
    let text = credentials::render(&Secret::new(SECRET.into()), CREATED);
    let err = credentials::write_atomic(&parent.join("web-credentials.toml"), &text, None).unwrap_err();
    assert!(!err.to_string().contains(SECRET), "{err}");
}

/// Review 0440 r2 f7: a token file that another user owns can be changed by that user (for example
/// the service user after a wrong `chown`): the reader refuses it and names the owner. The service
/// then is locked (only the sign-in page). The file of this test is never trusted: when the test
/// runs as root, the file goes to the user id 65534 (nobody).
#[cfg(unix)]
#[test]
fn a_token_file_not_owned_by_root_is_refused_and_the_reason_names_the_owner() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("web-credentials.toml");
    credentials::write_atomic(&path, &credentials::render(&Secret::new(SECRET.into()), CREATED), None).unwrap();
    if std::fs::metadata(&path).unwrap().uid() == 0 {
        std::os::unix::fs::chown(&path, Some(65534), None).unwrap();
    }
    let uid = std::fs::metadata(&path).unwrap().uid();
    let file = credentials::read(&path);
    match &file {
        FileToken::Bad(m) => {
            assert!(m.contains(&format!("owned by user id {uid}")) && m.contains("chown root:linkwatch"), "{m}");
            assert!(!m.contains(SECRET), "{m}");
            assert_eq!(credentials::split_fix(m).1, Some(format!("sudo chown root:linkwatch {}", path.display()).as_str()), "{m}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(Config::default().web.resolve(&file).source, TokenSource::BadFile, "locked: only the sign-in page");
}

/// Task 0512: the test switch of the owner rule does not exist in a release build. A file that the
/// owner of a `trust_test_dir` directory owns is still refused: a release build never trusts a
/// non-root owner. As root the file owner is root, which the rule trusts anyway: nothing to show.
#[cfg(all(unix, not(debug_assertions)))]
#[test]
fn a_release_build_refuses_a_non_root_owner_also_in_a_trusted_test_dir() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    credentials::trust_test_dir(dir.path());
    let path = dir.path().join("web-credentials.toml");
    credentials::write_atomic(&path, &credentials::render(&Secret::new(SECRET.into()), CREATED), None).unwrap();
    let uid = std::fs::metadata(&path).unwrap().uid();
    if uid == 0 {
        println!("skipped: the test runs as root, so the file is owned by root");
        return;
    }
    match credentials::read(&path) {
        FileToken::Bad(m) => assert!(m.contains(&format!("owned by user id {uid}, not root")), "{m}"),
        other => panic!("the test switch worked in a release build: {other:?}"),
    }
}

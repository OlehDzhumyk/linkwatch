//! The salt file of a session (task 0225).

use super::*;

/// The first call makes the salt (on Unix with mode 0600); a restarted run reads the same salt.
#[test]
fn the_salt_is_made_once_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let first = load_or_create(dir.path()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.path().join(ADDR_SALT_FILE)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert_eq!(load_or_create(dir.path()).unwrap(), first);
    assert!(!dir.path().join(TMP_FILE).exists(), "no temporary file is left");

    let other = tempfile::tempdir().unwrap();
    assert_ne!(load_or_create(other.path()).unwrap(), first, "each session has its own salt");
}

/// A damaged file is an error and stays: a new salt would make every hash look like a change.
#[test]
fn a_damaged_salt_file_is_an_error_and_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ADDR_SALT_FILE);
    for bad in ["", "zz", "0123456789abcdef0123456789abcdeg"] {
        fs::write(&path, bad).unwrap();
        let err = load_or_create(dir.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{bad:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
    fs::write(&path, "000102030405060708090a0b0c0d0e0f\n").unwrap();
    assert_eq!(load_or_create(dir.path()).unwrap(), std::array::from_fn(|i| i as u8));
}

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
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no temporary file is left");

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

/// Task 0598 (0536 f5): a temporary file of a crash, with the name before this task, does not block
/// the salt and gives it neither its content nor its mode.
#[test]
fn a_temporary_file_of_a_crash_does_not_block_the_salt_or_give_its_mode() {
    let dir = tempfile::tempdir().unwrap();
    let left = dir.path().join(".addr_salt.tmp");
    fs::write(&left, "half").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&left, fs::Permissions::from_mode(0o644)).unwrap();
    }
    let salt = load_or_create(dir.path()).unwrap();
    assert_eq!(load_or_create(dir.path()).unwrap(), salt);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.path().join(ADDR_SALT_FILE)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the salt file has the mode of the leftover");
    }
    assert_eq!(fs::read_to_string(&left).unwrap(), "half", "the leftover is not written");
    // The next open of the session removes it, also one with a name of this version.
    fs::write(dir.path().join(tmp_name().unwrap()), "half").unwrap();
    crate::recover::recover_session(dir.path(), chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()).unwrap();
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, [ADDR_SALT_FILE]);
}

/// The salt never goes through a link that has the name of a temporary file.
#[cfg(unix)]
#[test]
fn the_salt_is_not_written_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::NamedTempFile::new().unwrap();
    fs::write(other.path(), "keep").unwrap();
    let link = dir.path().join("link.tmp");
    std::os::unix::fs::symlink(other.path(), &link).unwrap();
    assert_eq!(write_new(&link, &[7; SALT_LEN]).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(other.path()).unwrap(), "keep");
}

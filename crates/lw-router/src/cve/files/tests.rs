use super::*;
use std::io::Write;
use std::path::PathBuf;

const MAX: usize = 1000;

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_file(path, Access::Service, |f| f.write_all(bytes))
}

#[test]
fn a_read_has_a_size_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    assert_eq!(read_file(&path, MAX).unwrap(), None, "no file is no error");
    for (len, readable) in [(0, true), (MAX, true), (MAX + 1, false)] {
        fs::write(&path, vec![7; len]).unwrap();
        assert_eq!(read_file(&path, MAX).ok().flatten().map(|b| b.len()), readable.then_some(len), "{len} bytes");
    }
}

#[test]
fn only_a_whole_gzip_file_below_the_limit_unpacks() {
    let text = b"public records ".repeat(20);
    let packed = pack(&text).unwrap();
    assert_eq!(unpack(&packed, MAX).unwrap(), text);
    assert_eq!(unpack(&pack(&[0; MAX]).unwrap(), MAX).unwrap().len(), MAX);
    let bomb = pack(&vec![0; 4 << 20]).unwrap();
    assert!(bomb.len() < 10_000, "the file itself is small");
    let mut wrong_sum = packed.clone();
    let sum = wrong_sum.len() - 8;
    wrong_sum[sum] ^= 1;
    for (name, bytes) in [
        ("a bomb", bomb),
        ("cut", packed[..packed.len() - 9].to_vec()),
        ("only the header", packed[..10].to_vec()),
        ("a wrong checksum", wrong_sum),
        ("not gzip", text),
        ("empty", vec![]),
    ] {
        assert!(unpack(&bytes, MAX).is_err(), "{name}");
    }
}

/// It stands for a pipe too, which `std` cannot make: the open of a pipe has no end, so the file type comes first.
#[cfg(unix)]
#[test]
fn a_socket_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s");
    let _socket = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert_eq!(read_file(&path, MAX).unwrap_err().kind(), io::ErrorKind::InvalidData);
}

/// A link could name a file that only this service can read, and a read of a device has no end.
#[cfg(unix)]
#[test]
fn a_link_or_a_device_is_not_read() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("real"), b"x").unwrap();
    symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
    symlink("/dev/zero", dir.path().join("zero")).unwrap();
    symlink(dir.path().join("absent"), dir.path().join("broken")).unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    for name in ["link", "zero", "broken", "folder"] {
        assert!(read_file(&dir.path().join(name), MAX).is_err(), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_write_replaces_a_link_and_not_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let (target, link) = (dir.path().join("target"), dir.path().join("f"));
    fs::write(&target, b"other").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    write(&link, b"new").unwrap();
    assert_eq!((fs::read(&target).unwrap(), fs::read(&link).unwrap()), (b"other".to_vec(), b"new".to_vec()));
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
}

/// No space, or a crash of the writer: the old file stays whole, and no part of the new one stays.
#[test]
fn a_failed_write_keeps_the_old_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    write(&path, b"old").unwrap();
    let full = replace_file(&path, Access::Service, |f| {
        f.write_all(b"ne")?;
        Err(io::ErrorKind::StorageFull.into())
    });
    assert_eq!(full.unwrap_err().kind(), io::ErrorKind::StorageFull);
    assert_eq!((fs::read(&path).unwrap(), names(dir.path())), (b"old".to_vec(), vec!["f".to_string()]));

    let folder = dir.path().join("g");
    fs::create_dir_all(folder.join("x")).unwrap();
    assert!(write(&folder, b"new").is_err(), "a folder is at the path");
    assert_eq!(names(dir.path()), ["f", "g"]);
}

/// Another writer is in the middle of its write: it has its own temporary file.
#[test]
fn two_writers_do_not_break_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    replace_file(&path, Access::Service, |first| {
        first.write_all(b"first, ")?;
        write(&path, b"second")?;
        assert_eq!(fs::read(&path)?, b"second");
        first.write_all(b"whole")
    })
    .unwrap();
    assert_eq!((fs::read(&path).unwrap(), names(dir.path())), (b"first, whole".to_vec(), vec!["f".to_string()]));
}

/// A crash leaves the temporary file. A later write removes it, but not the file of a writer that works now.
#[test]
fn an_old_temporary_file_goes_away() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    let temporary = |n: u32| -> PathBuf { dir.path().join(format!(".f.1-{n}.tmp")) };
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    File::create(temporary(1)).unwrap().set_modified(old).unwrap();
    File::create(temporary(2)).unwrap();
    write(&path, b"new").unwrap();
    assert_eq!(names(dir.path()), [".f.1-2.tmp", "f"]);
}

#[cfg(unix)]
#[test]
fn a_new_file_has_the_mode_and_the_owner_that_the_service_needs() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
    let data_dir = tempfile::tempdir().unwrap();
    // Root (CI) can give the data directory to another user, as an installation does.
    let is_root = chown(data_dir.path(), Some(4242), Some(4243)).is_ok();
    let owner = |path: &Path| {
        let meta = fs::metadata(path).unwrap();
        (meta.uid(), meta.gid(), meta.permissions().mode() & 0o777)
    };
    let (uid, gid, _) = owner(data_dir.path());
    assert!(!is_root || (uid, gid) == (4242, 4243));

    let dir = data_dir.path().join("cve");
    make_dir(&dir).unwrap();
    // A command of root that stopped before the owner change: the next write corrects the folder.
    assert!(!is_root || chown(&dir, Some(0), Some(0)).is_ok());
    make_dir(&dir).unwrap();
    write(&dir.join("saved"), b"x").unwrap();
    replace_file(&dir.join("bundle"), Access::Everyone, |f| f.write_all(b"x")).unwrap();
    assert_eq!(owner(&dir), (uid, gid, 0o750));
    assert_eq!(owner(&dir.join("saved")), (uid, gid, 0o640));
    assert_eq!(owner(&dir.join("bundle")), (uid, gid, 0o644));
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_the_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("cve")).unwrap();
    fs::write(dir.path().join("file"), b"").unwrap();
    for name in ["cve", "file", "absent/cve"] {
        assert!(make_dir(&dir.path().join(name)).is_err(), "{name}");
    }
}

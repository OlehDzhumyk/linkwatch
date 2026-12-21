//! Task 0555: the evidence lines of the store name the session by its time stamp.

use super::*;
use crate::session_id::capture::capture;
use crate::session_id::log_tests::{SESSION, STAMP, assert_named};

#[test]
fn a_broken_index_line_has_the_stamp() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join(SESSION);
    make_dirs(&dir).unwrap();
    std::fs::write(index::dir_of(&dir).join(index::INDEX_FILE), "not json").unwrap();
    let (lines, _g) = capture();
    index::read(&dir).unwrap();
    assert_named(&lines, d.path(), "broken index.json", STAMP, &dir);
}

#[test]
fn a_head_file_that_cannot_be_removed_is_named_by_its_stamp() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join(SESSION);
    let head = index::dir_of(&dir).join(format!("k{}", head::HEAD_SUFFIX));
    std::fs::create_dir_all(&head).unwrap(); // a directory: remove_file fails, also for root
    let (lines, _g) = capture();
    head::remove(&dir, "k");
    assert_named(&lines, d.path(), "cannot remove the head file", &format!("{STAMP}/evidence/k.head.json.gz"), &head);
}

#[test]
fn evidence_dirs_that_cannot_be_made_are_named_by_the_stamp() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join(SESSION);
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(index::dir_of(&dir), "a file in the place of the directory").unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let (lines, _g) = capture();
    Driver::new(dir.clone(), Arc::new(crate::SystemClock), rt.handle().clone(), &crate::retention::Incident::default());
    assert_named(&lines, d.path(), "cannot make the evidence dirs", STAMP, &dir);
}

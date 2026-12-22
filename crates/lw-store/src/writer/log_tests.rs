//! Task 0555: the writer lines about a day file name it by the time stamp of its session.

use super::*;
use crate::session_id::capture::capture;
use crate::session_id::log_tests::{SESSION, STAMP, assert_hidden, assert_named};

/// A writer of an empty session with the default hooks.
pub(super) fn writer(data_dir: &Path, rt: &tokio::runtime::Runtime) -> Writer {
    let dir = data_dir.join(SESSION);
    std::fs::create_dir(&dir).unwrap();
    Writer::new(WriterInit {
        dir,
        data_dir: data_dir.to_path_buf(),
        run: "r".into(),
        next_seq: 0,
        last_day: None,
        cfg: Storage::default(),
        sink: Arc::new(()),
        hooks: Hooks::default(),
        rt: rt.handle().clone(),
        queue_dropped: Arc::default(),
        boot_id: "b".into(),
        lock: fd_lock::RwLock::new(File::create(data_dir.join(".lock")).unwrap()),
    })
}

/// Hard case: the error text holds the path too.
#[test]
fn a_failed_write_is_named_by_its_stamp_also_in_the_error() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    let file = d.path().join(SESSION).join("events-20261201.jsonl");
    let (lines, _g) = capture();
    w.schedule_retry(Stream::Events, &io::Error::other(format!("cannot open {}", file.display())), &file);
    let want = format!("{STAMP}/events-20261201.jsonl");
    assert_named(&lines, d.path(), "write failed, will reopen", &want, &file);
    let cause = format!("cannot open {want}");
    assert!(lines.visible().iter().any(|l| l.contains(&cause)), "the cause stays in the line: {:?}", lines.visible());
}

/// Review 0555 r1 f1: the error of the final flush goes to an ERROR line of the caller.
#[test]
fn a_summary_that_cannot_be_written_is_named_by_its_stamp_in_the_error() {
    let d = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut w = writer(d.path(), &rt);
    std::fs::create_dir(d.path().join(SESSION).join(SUMMARY_FILE)).unwrap(); // the rename over it fails
    let e = format!("{:#}", w.finish(Some(serde_json::json!({}))).unwrap_err());
    assert!(e.starts_with(&format!("cannot write {STAMP}/summary.json: ")), "{e}");
    assert_hidden(&e, d.path());
}

#[test]
fn a_truncated_tail_is_named_by_its_stamp() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join(SESSION).join("events-20261201.jsonl");
    std::fs::create_dir(d.path().join(SESSION)).unwrap();
    std::fs::write(&file, "{\"seq\":1}\n{\"seq\":2").unwrap();
    let (lines, _g) = capture();
    open_append(&file).unwrap();
    assert_named(&lines, d.path(), "truncated partial tail", &format!("{STAMP}/events-20261201.jsonl"), &file);
}

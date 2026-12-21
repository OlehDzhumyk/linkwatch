//! Task 0552 (review 0546 r1 f1): a deletion line names the session by its time stamp. The name
//! ends with the point (`_kitchen-wifi`), a place in the home; the journal goes into public bug
//! reports. Names are invented.

use super::*;
use crate::session_id::capture;

const SESSION: &str = "20261201T101010Z_kitchen-wifi";

/// Hard cases: a day and a bundle of a session with a point; a point that holds `_` and `-`.
#[test]
fn a_deletion_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let (lines, _g) = capture::capture();
    for session in [SESSION, "20261201T101010Z_hall_2-b"] {
        let f = d.path().join(format!("{}.jsonl", session.len()));
        std::fs::write(&f, b"{}\n").unwrap();
        let p = plan::Day { session: session.into(), day, disk: 3, budget: 3, claimed: false, session_last: day };
        unlink(&p, std::slice::from_ref(&f), RetentionRule::Age);
        std::fs::write(&f, b"{}\n").unwrap();
        let b = bundles::Bundle { session: session.into(), key: "k".into(), day, written: None, bytes: 3, read: false, kept_first: false };
        bundles::unlink(&b, &f, RetentionRule::BundleAge);
    }
    let shown = lines.visible();
    let deleted: Vec<_> = shown.iter().filter(|l| l.contains("retention: deleted")).collect();
    assert_eq!(deleted.len(), 4, "{shown:?}");
    for l in deleted {
        assert!(l.contains("20261201T101010Z"), "{l}");
    }
    for l in &shown {
        assert!(!l.contains("kitchen") && !l.contains("hall"), "a point in a journal line: {l}");
    }
}

/// Task 0555: a day file that cannot be deleted is named by the stamp and the file name.
#[test]
fn a_day_file_that_cannot_be_deleted_is_named_by_its_stamp() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join(SESSION).join("events-20261201.jsonl");
    std::fs::create_dir_all(&f).unwrap(); // a directory: remove_file fails, also for root
    let (lines, _g) = capture::capture();
    scan::unlink_day(std::slice::from_ref(&f));
    crate::session_id::log_tests::assert_named(&lines, d.path(), "cannot delete day file", "20261201T101010Z/events-20261201.jsonl", &f);
}

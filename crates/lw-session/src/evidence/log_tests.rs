//! Task 0552 (review 0546 r1 f1): the line of a session whose evidence index cannot be read names
//! the session by its time stamp. The directory name ends with the point, a place in the home, and
//! the full path holds the data dir. Names are invented.

use super::*;

#[path = "../../../lw-run/src/log/capture.rs"]
mod capture;

/// Hard cases: a point with `_` and `-`; the path of a session directory.
#[test]
fn an_unreadable_index_line_has_the_session_time_stamp_and_no_point() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("20261201T101010Z_kitchen_wifi-2");
    // A directory where the index file should be: reading it fails with an error that is not "missing".
    std::fs::create_dir_all(dir.join("evidence").join("index.json")).unwrap();
    let (lines, _g) = capture::capture();
    let views = PackViews::load(std::slice::from_ref(&dir), |_| true);
    assert!(views.views().is_empty());
    let shown = lines.visible();
    let line: Vec<_> = shown.iter().filter(|l| l.contains("evidence index not readable")).collect();
    assert_eq!(line.len(), 1, "{shown:?}");
    assert!(line[0].contains("20261201T101010Z"), "{line:?}");
    for l in &shown {
        let path = d.path().to_string_lossy();
        assert!(!l.contains("kitchen") && !l.contains(path.as_ref()), "a point or a path in a journal line: {l}");
    }
}

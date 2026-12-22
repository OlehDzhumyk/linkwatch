//! The look of the CLI in the event list, on the files of a real store.

use super::*;
use crate::mark_intake::tests::stored_mark;
use std::io::Write;

fn recorded(id: &str) -> Waited {
    Waited::Result(Outcome::Recorded { id: id.into() })
}

fn look(data: &Path, waited: Waited) -> Waited {
    confirm_within(data, waited, Duration::ZERO)
}

/// Only a complete `mark` line with the id, in an events file that was written now, is a proof.
#[tokio::test]
async fn a_result_stands_only_when_the_event_list_has_its_mark() {
    let data = tempfile::tempdir().unwrap();
    let id = stored_mark(data.path()).await;
    let merged = |id: &str| Waited::Result(Outcome::Merged { id: id.into() });
    for waited in [recorded(&id), merged(&id), Waited::Result(Outcome::Refused), Waited::NoResult, Waited::NotTaken] {
        assert_eq!(look(data.path(), waited.clone()), waited);
    }
    let other = "m-20260301T120000Z-ffff";
    for waited in [recorded(other), merged(other)] {
        assert_eq!(look(data.path(), waited), Waited::NotListed { id: other.into() });
    }

    // The writer is in the middle of the line of `other`: it can still fail.
    let events = events_file(data.path());
    let line = std::fs::read_to_string(&events).unwrap().lines().find(|l| l.contains(&id)).unwrap().replace(&id, other);
    let mut file = std::fs::File::options().append(true).open(&events).unwrap();
    file.write_all(line.as_bytes()).unwrap();
    assert_eq!(look(data.path(), recorded(other)), Waited::NotListed { id: other.into() }, "half a line");
    file.write_all(b"\n").unwrap();
    assert_eq!(look(data.path(), recorded(other)), recorded(other));

    // An id in the note of another mark is no mark.
    let in_note = "m-20260301T120002Z-0002";
    let line = line.replacen("\"kind\":\"mark\"", &format!("\"kind\":\"mark\",\"note\":\"{in_note}\""), 1);
    assert!(line.contains(in_note), "{line}");
    writeln!(file, "{line}").unwrap();
    assert_eq!(look(data.path(), recorded(in_note)), Waited::NotListed { id: in_note.into() });

    file.set_modified(SystemTime::now() - LIST_RECENT * 2).unwrap();
    assert_eq!(look(data.path(), recorded(&id)), Waited::NotListed { id }, "an old file is not read");
}

/// An older service answers before its store writes the line: the CLI looks again.
#[tokio::test]
async fn a_mark_that_comes_a_moment_after_the_answer_is_found() {
    let data = tempfile::tempdir().unwrap();
    let id = stored_mark(data.path()).await;
    let (events, hidden) = (events_file(data.path()), data.path().join("later"));
    std::fs::rename(&events, &hidden).unwrap();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(RESULT_LOOK * 2);
        std::fs::rename(&hidden, &events).unwrap();
    });
    assert_eq!(confirm_within(data.path(), recorded(&id), Duration::from_secs(30)), recorded(&id));
    writer.join().unwrap();
}

fn events_file(data: &Path) -> std::path::PathBuf {
    let files = std::fs::read_dir(data).unwrap().flatten().filter_map(|s| list_stream_files(&s.path()).ok()).flatten();
    files.into_iter().find(|f| f.stream == Stream::Events).expect("an events file").path
}

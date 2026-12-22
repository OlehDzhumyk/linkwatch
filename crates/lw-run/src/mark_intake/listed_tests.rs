//! The look of the CLI in the event list, on the files of a real store.

use super::*;
use crate::mark_intake::tests::stored_mark;
use std::io::Write;

fn recorded(id: &str) -> Waited {
    Waited::Result(Outcome::Recorded { id: id.into() })
}

fn look(data: &Path, waited: Waited) -> Waited {
    confirm_with(data, waited, Duration::ZERO, || {})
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

    // The clock stepped forward after the write: the file looks old, but it is the newest one.
    file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    assert_eq!(look(data.path(), recorded(&id)), recorded(&id));
    let newer = data.path().join("newer");
    std::fs::create_dir(&newer).unwrap();
    std::fs::write(newer.join(events.file_name().unwrap()), "").unwrap();
    assert_eq!(look(data.path(), recorded(&id)), Waited::NotListed { id }, "an old file is not read");
}

/// The list cannot be read: the answer is not "the list does not have it". A mark that the readable
/// part has is there.
#[tokio::test]
async fn an_event_list_that_cannot_be_read_is_not_a_list_without_the_mark() {
    let data = tempfile::tempdir().unwrap();
    let id = stored_mark(data.path()).await;
    let other = "m-20260301T120000Z-ffff";
    // A dir in the place of an events file: the open or the read of it fails, also for root.
    let broken = data.path().join("broken");
    std::fs::create_dir_all(broken.join(events_file(data.path()).file_name().unwrap())).unwrap();
    std::fs::write(broken.join("events-20260301.jsonl.gz"), "no gzip").unwrap();
    assert_eq!(look(data.path(), recorded(other)), Waited::ListNotRead { id: other.into() });
    assert_eq!(look(data.path(), recorded(&id)), recorded(&id));
    let gone = data.path().join("gone");
    assert_eq!(look(&gone, recorded(&id)), Waited::ListNotRead { id });
}

/// An older service answers before its store writes the line: the CLI looks again.
#[tokio::test]
async fn a_mark_that_comes_a_moment_after_the_answer_is_found() {
    let data = tempfile::tempdir().unwrap();
    let id = stored_mark(data.path()).await;
    let (events, hidden) = (events_file(data.path()), data.path().join("later"));
    std::fs::rename(&events, &hidden).unwrap();
    let mut looks = 0;
    let found = confirm_with(data.path(), recorded(&id), Duration::from_secs(60), || {
        looks += 1;
        if looks == 2 {
            std::fs::rename(&hidden, &events).unwrap();
        }
    });
    assert_eq!((found, looks), (recorded(&id), 2));
}

fn events_file(data: &Path) -> std::path::PathBuf {
    let files = std::fs::read_dir(data).unwrap().flatten().filter_map(|s| list_stream_files(&s.path()).ok()).flatten();
    files.into_iter().find(|f| f.stream == Stream::Events).expect("an events file").path
}

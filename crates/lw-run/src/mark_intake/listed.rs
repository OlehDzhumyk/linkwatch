//! Is the mark that a result names in the event list? The CLI looks itself (task 0607): a service of
//! an older version says "recorded" when it gave the mark to its store, and the store can lose it.

use super::limits::{LIST_LOOK, LIST_RECENT, RESULT_LOOK};
use super::result::{Outcome, Waited};
use crate::model::{Envelope, EventKind, Record, Stream};
use lw_store::read::{Line, read_range};
use lw_store::{StreamFile, list_stream_files};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// `waited`, but a mark that is not in the event list of a session of `data_dir` is
/// [`Waited::NotListed`]. Looks for at most [`LIST_LOOK`]: a new service answers after the write, and
/// an older one a moment before it.
pub fn confirm(data_dir: &Path, waited: Waited) -> Waited {
    confirm_with(data_dir, waited, LIST_LOOK, || std::thread::sleep(RESULT_LOOK))
}

/// [`confirm`] with the `pause` between two looks (a test acts as the store in it).
fn confirm_with(data_dir: &Path, waited: Waited, limit: Duration, mut pause: impl FnMut()) -> Waited {
    let (Waited::Result(Outcome::Recorded { id }) | Waited::Result(Outcome::Merged { id })) = &waited else { return waited };
    let start = Instant::now();
    loop {
        let late = start.elapsed() >= limit;
        if is_listed(data_dir, id) {
            return waited;
        }
        if late {
            return Waited::NotListed { id: id.clone() };
        }
        pause();
    }
}

fn is_listed(data_dir: &Path, id: &str) -> bool {
    let Ok(sessions) = std::fs::read_dir(data_dir) else { return false };
    let files = sessions.flatten().filter_map(|s| list_stream_files(&s.path()).ok()).flatten();
    files.filter(|f| f.stream == Stream::Events && is_recent(&f.path)).any(|f| holds(&f, id))
}

/// Written in the last [`LIST_RECENT`]. The time of the file and not its day: after a clock step the
/// day of the running file is not the day of now. A time that cannot be read, or one ahead of now,
/// counts as recent.
fn is_recent(path: &Path) -> bool {
    let written = std::fs::metadata(path).and_then(|m| m.modified());
    written.ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_none_or(|age| age <= LIST_RECENT)
}

fn holds(file: &StreamFile, id: &str) -> bool {
    let mut found = false;
    let read = read_range(&file.path, file.gz, 0, true, |line| {
        if let Line::Ok(bytes) = line {
            found = is_mark(bytes, id);
        }
        !found
    });
    read.is_ok() && found
}

fn is_mark(line: &[u8], id: &str) -> bool {
    // The bytes first: a line of another event is not parsed.
    line.windows(id.len()).any(|w| w == id.as_bytes())
        && matches!(Envelope::from_line(line), Ok(Envelope { rec: Record::Event(EventKind::Mark(m)), .. }) if m.id == id)
}

#[cfg(test)]
#[path = "listed_tests.rs"]
mod tests;

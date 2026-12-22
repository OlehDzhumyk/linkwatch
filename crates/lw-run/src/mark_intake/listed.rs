//! Is the mark that a result names in the event list? The CLI looks itself (task 0607): a service of
//! an older version says "recorded" when it gave the mark to its store, and the store can lose it.

use super::limits::{LIST_LOOK, LIST_RECENT, RESULT_LOOK};
use super::result::{self, Outcome, Waited};
use crate::model::{Envelope, EventKind, Record, Stream};
use lw_store::read::{Line, read_range};
use lw_store::{StreamFile, list_stream_files};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// What became of `request` (`linkwatch mark`): the result of the service, checked in the event list.
pub fn wait(data_dir: &Path, request: &Path, limit: Duration) -> Waited {
    confirm(data_dir, result::wait(request, limit))
}

/// `waited`, but a mark that is not in the event list of a session of `data_dir` is
/// [`Waited::NotListed`], or [`Waited::ListNotRead`] when a part of the list was not readable. Looks
/// for at most [`LIST_LOOK`]: a new service answers after the write, and an older one a moment
/// before it.
fn confirm(data_dir: &Path, waited: Waited) -> Waited {
    confirm_with(data_dir, waited, LIST_LOOK, || std::thread::sleep(RESULT_LOOK))
}

/// [`confirm`] with the `pause` between two looks (a test acts as the store in it).
fn confirm_with(data_dir: &Path, waited: Waited, limit: Duration, mut pause: impl FnMut()) -> Waited {
    let (Waited::Result(Outcome::Recorded { id }) | Waited::Result(Outcome::Merged { id })) = &waited else { return waited };
    let start = Instant::now();
    loop {
        let late = start.elapsed() >= limit;
        let look = is_listed(data_dir, id);
        if matches!(look, Ok(true)) {
            return waited;
        }
        if late {
            let id = id.clone();
            return if look.is_ok() { Waited::NotListed { id } } else { Waited::ListNotRead { id } };
        }
        pause();
    }
}

/// True when a recent events file has the mark. An error counts only when no file has the mark: the
/// mark can be in the part that was not read.
fn is_listed(data_dir: &Path, id: &str) -> io::Result<bool> {
    let mut failed = None;
    let mut files: Vec<(StreamFile, Option<SystemTime>)> = Vec::new();
    for entry in std::fs::read_dir(data_dir)? {
        match entry.and_then(|e| if e.file_type()?.is_dir() { list_stream_files(&e.path()) } else { Ok(Vec::new()) }) {
            Ok(found) => files.extend(found.into_iter().filter(|f| f.stream == Stream::Events).map(with_time)),
            Err(e) => failed = Some(e),
        }
    }
    for f in recent(files, SystemTime::now()) {
        match holds(&f, id) {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(e) => failed = Some(e),
        }
    }
    failed.map_or(Ok(false), Err)
}

fn with_time(file: StreamFile) -> (StreamFile, Option<SystemTime>) {
    let written = std::fs::metadata(&file.path).and_then(|m| m.modified()).ok();
    (file, written)
}

/// The files written in the last [`LIST_RECENT`], and always the newest one: when the clock steps
/// forward after the write, the file of the mark looks old. The time of the file and not its day:
/// after a clock step the day of the running file is not the day of now. A time that cannot be read,
/// or one ahead of `now`, counts as recent.
fn recent(files: Vec<(StreamFile, Option<SystemTime>)>, now: SystemTime) -> Vec<StreamFile> {
    let age = |t: Option<SystemTime>| t.and_then(|t| now.duration_since(t).ok());
    let newest = files.iter().filter_map(|(_, t)| age(*t)).min();
    let is_recent = |t| age(t).is_none_or(|a| a <= LIST_RECENT || Some(a) == newest);
    files.into_iter().filter(|(_, t)| is_recent(*t)).map(|(f, _)| f).collect()
}

fn holds(file: &StreamFile, id: &str) -> io::Result<bool> {
    let mut found = false;
    let read = read_range(&file.path, file.gz, 0, true, |line| {
        if let Line::Ok(bytes) = line {
            found = is_mark(bytes, id);
        }
        !found
    })?;
    if read.failed && !found {
        return Err(io::Error::other("the events file ends with a read error"));
    }
    Ok(found)
}

fn is_mark(line: &[u8], id: &str) -> bool {
    // The bytes first: a line of another event is not parsed.
    line.windows(id.len()).any(|w| w == id.as_bytes())
        && matches!(Envelope::from_line(line), Ok(Envelope { rec: Record::Event(EventKind::Mark(m)), .. }) if m.id == id)
}

#[cfg(test)]
#[path = "listed_tests.rs"]
mod tests;

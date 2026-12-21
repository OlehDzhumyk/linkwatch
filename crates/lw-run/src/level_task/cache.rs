//! The last `evidence_level` event of a session, kept between the requests of `GET /api/level`
//! (task 0487, quality review should 3; the pattern of `lw_session::evidence::marks::MarkCache`).
//! The web asks on every view of the System tab; a request must not read every event of a long
//! session again.

use super::*;

/// The most session dirs kept at one time (one in a real process; tests use more).
const MAX_ENTRIES: usize = 8;

/// An events day file as the cache compares it: path, size, modification time (mtime), inode. The
/// inode tells a file replaced by rename (as rsync does) with one of the same size and mtime apart
/// (review f4). A `cp -p` onto the same file keeps the inode: it shows at the next append.
type FileStamp = (PathBuf, u64, Option<SystemTime>, u64);

/// The events of one session dir as the last call saw them.
struct Seen {
    /// The stamps of every events day file.
    all: Vec<FileStamp>,
    /// The stamps of the day files before the newest day, and their last level event.
    old: Vec<FileStamp>,
    old_last: Option<EvidenceLevelEvent>,
    last: Option<EvidenceLevelEvent>,
}

/// The last level event of one session dir, and the event lines read for it in this process.
///
/// - No file changed since the last call (same paths, sizes, mtimes and inodes): no line is read.
/// - Only the newest day file changed (the run appends there): only that day is read.
/// - Another file changed (a new day, a compressed or deleted day): the newest day and then the
///   whole stream are read (the first call too, when the session has more than one day).
///
/// Each new event line changes the newest file, so a new level event shows at the next call.
#[derive(Default)]
pub struct LevelCache {
    dir: PathBuf,
    seen: Option<Seen>,
    read: u64,
}

impl LevelCache {
    /// The last `evidence_level` event of the session in `dir`.
    pub fn last(&mut self, dir: &Path) -> Option<EvidenceLevelEvent> {
        if self.dir != dir {
            *self = Self { dir: dir.to_path_buf(), ..Self::default() };
        }
        let files: Vec<store::StreamFile> =
            store::list_stream_files(dir).unwrap_or_default().into_iter().filter(|f| f.stream == Stream::Events).collect();
        let all: Vec<FileStamp> = files.iter().map(stamp_of).collect();
        if let Some(seen) = self.seen.as_ref().filter(|s| s.all == all) {
            return seen.last.clone();
        }
        let newest = files.last().map(|f| f.day);
        let old: Vec<FileStamp> = files.iter().filter(|f| Some(f.day) < newest).map(stamp_of).collect();
        let today = newest.map(|day| self.levels(store::read::iter_since(dir, Stream::Events, day))).unwrap_or_default();
        let old_last = match self.seen.take() {
            Some(s) if s.old == old => s.old_last,
            _ if old.is_empty() => None,
            _ => {
                let ids: HashSet<(String, u64)> = today.iter().map(|(id, _)| id.clone()).collect();
                let all_lines = self.levels(store::read::iter(dir, Stream::Events));
                all_lines.into_iter().filter(|(id, _)| !ids.contains(id)).map(|(_, ev)| ev).next_back()
            }
        };
        let last = today.into_iter().map(|(_, ev)| ev).next_back().or_else(|| old_last.clone());
        self.seen = Some(Seen { all, old, old_last, last: last.clone() });
        last
    }

    /// The level events of `lines` with their (run, seq); counts every line read.
    fn levels(&mut self, lines: impl Iterator<Item = Envelope>) -> Vec<((String, u64), EvidenceLevelEvent)> {
        let mut out = Vec::new();
        for e in lines {
            self.read += 1;
            if let Record::Event(EventKind::EvidenceLevel(ev)) = e.rec {
                out.push(((e.run, e.seq), ev));
            }
        }
        out
    }

    /// The event lines that the calls for this dir read, in total.
    pub fn lines_read(&self) -> u64 {
        self.read
    }
}

fn stamp_of(f: &store::StreamFile) -> FileStamp {
    let meta = std::fs::metadata(&f.path).ok();
    let ino = meta.as_ref().map_or(0, inode_of);
    (f.path.clone(), meta.as_ref().map_or(0, |m| m.len()), meta.and_then(|m| m.modified().ok()), ino)
}

#[cfg(unix)]
fn inode_of(m: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(m)
}

/// Another system: no inode; the key keeps the path, the size and the time.
#[cfg(not(unix))]
fn inode_of(_m: &std::fs::Metadata) -> u64 {
    0
}

static KEPT: Mutex<Vec<LevelCache>> = Mutex::new(Vec::new());

fn kept<R>(dir: &Path, f: impl FnOnce(&mut LevelCache) -> R) -> R {
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let i = match kept.iter().position(|c| c.dir == dir) {
        Some(i) => i,
        None => {
            if kept.len() >= MAX_ENTRIES {
                kept.remove(0);
            }
            kept.push(LevelCache { dir: dir.to_path_buf(), ..LevelCache::default() });
            kept.len() - 1
        }
    };
    f(&mut kept[i])
}

/// The last `evidence_level` event of the session in `dir`, from the cache of this process.
pub fn last_level_event_kept(dir: &Path) -> Option<EvidenceLevelEvent> {
    kept(dir, |c| c.last(dir))
}

/// The event lines that [`last_level_event_kept`] read for `dir` in this process, in total.
pub fn level_lines_read(dir: &Path) -> u64 {
    kept(dir, |c| c.lines_read())
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;

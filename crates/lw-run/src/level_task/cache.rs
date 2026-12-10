//! The last `evidence_level` event of a session, kept between the requests of `GET /api/level`
//! (task 0487, quality review should 3; the pattern of `lw_session::evidence::marks::MarkCache`).
//! The web asks on every view of the System tab; a request must not read every event of a long
//! session again.

use super::*;

/// The most session dirs kept at one time (one in a real process; tests use more).
const MAX_ENTRIES: usize = 8;

/// The last level event of one session dir, and the event lines read for it in this process.
#[derive(Default)]
pub struct LevelCache {
    dir: PathBuf,
    last: Option<EvidenceLevelEvent>,
    read: u64,
}

impl LevelCache {
    /// The last `evidence_level` event of the session in `dir`.
    pub fn last(&mut self, dir: &Path) -> Option<EvidenceLevelEvent> {
        if self.dir != dir {
            *self = Self { dir: dir.to_path_buf(), ..Self::default() };
        }
        self.last = None;
        for e in store::read::iter(dir, Stream::Events) {
            self.read += 1;
            if let Record::Event(EventKind::EvidenceLevel(ev)) = e.rec {
                self.last = Some(ev);
            }
        }
        self.last.clone()
    }

    /// The event lines that the calls for this dir read, in total.
    pub fn lines_read(&self) -> u64 {
        self.read
    }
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

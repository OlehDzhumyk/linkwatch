//! `<session>/evidence/index.json` (ADR 0018 D1, D2): the one writer of the index. Only the store
//! of the holder of `<data_dir>/.lock` calls it, the bundle job that goes on after its close (`jobs`),
//! and the recovery of closed sessions (`closed`). One lock orders the writes of one process. The
//! jobs can outlive the lock of the data dir, so a second process is not ordered with them
//! (docs/STORE.md §3).

use super::limits::{DAY_LIMIT_BYTES, MARK_BUNDLES_PER_DAY, PENDING_MAX};
use super::{EVIDENCE_DIR, Trigger};
use crate::model::{
    EvidenceBundle, EvidenceEntry, EvidenceIndex, EvidenceKind, EvidenceRead, EvidenceStatus, NotWrittenReason, ReportState, Verdict,
    evidence_read,
};
use chrono::{DateTime, NaiveDate, Utc};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) const INDEX_FILE: &str = "index.json";

/// Orders the read-change-write of every index of the process.
static LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn dir_of(session_dir: &Path) -> PathBuf {
    session_dir.join(EVIDENCE_DIR)
}

/// The index of a session; empty when there is none or it is broken. `Err` for a newer format, and
/// for a verdict name of a later linkwatch: this build must not write over them.
pub(crate) fn read(session_dir: &Path) -> io::Result<EvidenceIndex> {
    match std::fs::read(dir_of(session_dir).join(INDEX_FILE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(EvidenceIndex::default()),
        Err(e) => Err(e),
        Ok(bytes) => match evidence_read::<EvidenceIndex>(&bytes) {
            EvidenceRead::Read(_) if has_later_verdict(&bytes) => Err(io::Error::other("index with a verdict of a later linkwatch")),
            EvidenceRead::Read(i) => Ok(i),
            EvidenceRead::Newer(v) => Err(io::Error::other(format!("index of a newer bundle format (v {v})"))),
            EvidenceRead::Malformed => {
                tracing::warn!(dir = %crate::session_id::journal_dir(session_dir), "evidence: broken index.json; a new one is written");
                Ok(EvidenceIndex::default())
            }
        },
    }
}

/// A report part names a verdict that this build does not know. It reads as `Unknown`, so a write
/// would lose the name (task 0770).
fn has_later_verdict(bytes: &[u8]) -> bool {
    let index: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
    let mut names = index["entries"].as_array().into_iter().flatten().filter_map(|e| e["report"]["verdict"].as_str());
    names.any(|n| Verdict::ALL.iter().all(|v| v.as_str() != n))
}

/// Reads, changes and writes the index under the process lock (`write_atomic`).
pub(crate) fn update<R>(session_dir: &Path, f: impl FnOnce(&mut EvidenceIndex) -> R) -> io::Result<R> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut idx = read(session_dir)?;
    let r = f(&mut idx);
    let bytes = serde_json::to_vec_pretty(&idx).map_err(io::Error::other)?;
    crate::write_atomic(&dir_of(session_dir).join(INDEX_FILE), &bytes)?;
    Ok(r)
}

/// `<kind>-<YYYYMMDDTHHMMSSZ>` of `at`.
pub(crate) fn base_key(kind: EvidenceKind, at: DateTime<Utc>) -> String {
    format!("{}-{}", kind.as_str(), at.format("%Y%m%dT%H%M%SZ"))
}

/// The onset of the head file `<key>.head.json.gz`, when there is one.
pub(crate) fn head_onset(session_dir: &Path, key: &str) -> Option<DateTime<Utc>> {
    super::head::read(session_dir, key).map(|b: EvidenceBundle| b.window.onset)
}

/// The key of a trigger (ADR 0018 D1 rule 1): the base key, then `-2`, `-3` in the same second. A
/// key is taken by an index entry, or by a head file of another onset.
pub(crate) fn key_for(idx: &EvidenceIndex, session_dir: &Path, kind: EvidenceKind, onset: DateTime<Utc>) -> String {
    let base = base_key(kind, onset);
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
        .find(|k| {
            let head_ok = head_onset(session_dir, k).is_none_or(|o| o == onset);
            !idx.entries.iter().any(|e| &e.key == k) && head_ok
        })
        .unwrap_or(base)
}

/// Adds the `pending` entry of a trigger. Returns its key: a new one for each call, so two marks of
/// the same moment are two bundles.
pub(crate) fn add_pending(idx: &mut EvidenceIndex, session_dir: &Path, t: &Trigger) -> String {
    let key = key_for(idx, session_dir, t.kind, t.onset);
    let (from, to) = t.window();
    idx.entries.push(EvidenceEntry {
        key: key.clone(),
        kind: t.kind,
        from,
        to,
        onset: t.onset,
        paths: t.paths.clone(),
        status: EvidenceStatus::Pending,
        reason: None,
        bytes: None,
        written_at: None,
        over_target: false,
        network_caused: t.network_caused,
        report: None,
        report_state: ReportState::NotMade,
    });
    key
}

/// The bytes of the written bundles whose onset is on `day` (ADR 0018 D2 rule 6).
pub(crate) fn day_bytes(idx: &EvidenceIndex, day: NaiveDate) -> u64 {
    idx.entries.iter().filter(|e| e.status == EvidenceStatus::Written && e.onset.date_naive() == day).filter_map(|e| e.bytes).sum()
}

/// The day limit (ADR 0013 D7): over 5 MB on the onset day, only network-caused incidents (absent
/// counts as network-caused) and marks are written.
pub(crate) fn over_day_limit(idx: &EvidenceIndex, t: &Trigger, len: u64) -> bool {
    let kept_first = t.kind == EvidenceKind::Mark || t.network_caused != Some(false);
    !kept_first && day_bytes(idx, t.onset.date_naive()) + len > DAY_LIMIT_BYTES
}

/// The mark day limit: [`MARK_BUNDLES_PER_DAY`] mark bundles are written on the onset day of `t`.
pub(crate) fn over_mark_limit(idx: &EvidenceIndex, t: &Trigger) -> bool {
    let day = t.onset.date_naive();
    let written = idx
        .entries
        .iter()
        .filter(|e| e.kind == EvidenceKind::Mark && e.status == EvidenceStatus::Written && e.onset.date_naive() == day)
        .count();
    t.kind == EvidenceKind::Mark && written >= MARK_BUNDLES_PER_DAY
}

/// The end of a written or not written entry.
pub(crate) enum Outcome {
    Written { bytes: u64, over_target: bool },
    NotWritten(NotWrittenReason),
}

pub(crate) fn finish(idx: &mut EvidenceIndex, key: &str, out: &Outcome, now: DateTime<Utc>) {
    let Some(e) = idx.entries.iter_mut().find(|e| e.key == key) else { return };
    match *out {
        Outcome::Written { bytes, over_target } => {
            (e.status, e.reason, e.bytes, e.written_at, e.over_target) =
                (EvidenceStatus::Written, None, Some(bytes), Some(now), over_target);
        }
        Outcome::NotWritten(r) => (e.status, e.reason) = (EvidenceStatus::NotWritten, Some(r)),
    }
}

pub(crate) fn is_pending(idx: &EvidenceIndex, key: &str) -> bool {
    idx.entries.iter().any(|e| e.key == key && e.status == EvidenceStatus::Pending)
}

/// A `pending` entry is old when its window ended more than `PENDING_MAX` ago.
pub(crate) fn is_old(e: &EvidenceEntry, now: DateTime<Utc>) -> bool {
    now - e.to > PENDING_MAX
}

/// Old `pending` entries become `not_written`/`failed` (ADR 0018 D4 rule 2). Only `left::settle` calls
/// it, because a complete bundle file counts first. An entry that has a builder does not end here
/// ([`super::jobs::Held`]).
pub(crate) fn expire(idx: &mut EvidenceIndex, session_dir: &Path, now: DateTime<Utc>) {
    let held = super::jobs::held_keys(session_dir);
    let ends = |e: &EvidenceEntry| e.status == EvidenceStatus::Pending && is_old(e, now) && !held.contains(&e.key);
    for e in idx.entries.iter_mut().filter(|e| ends(e)) {
        (e.status, e.reason) = (EvidenceStatus::NotWritten, Some(NotWrittenReason::Failed));
    }
}

/// Removes the temporary files of a killed run from `evidence/`. The caller has the build turn
/// (`jobs::turn`), so no build writes one, and the lock here stops a write of the index. The marks in
/// `read/` stay as they are: a command of another process writes them at any time.
pub(crate) fn remove_temp_files(session_dir: &Path) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    crate::recover::remove_temp_files(&dir_of(session_dir));
}

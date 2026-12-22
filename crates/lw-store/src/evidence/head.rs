//! The head part of an open incident and crash recovery (ADR 0018 D4 rules 3 and 4).
//!
//! At onset + 12 min, while the outage is open, the store writes `<key>.head.json.gz`: the 120 s
//! before the onset and the first 10 min. The bundle at the end takes it when the day files of that
//! part are gone, and deletes it. A head file found at open belongs to a run that stopped with the
//! outage open: the store ends it at the last stored line, with a `gap` to the restart.

use super::limits::{BEFORE_ONSET_S, FULL_AFTER_ONSET_S};
use super::write::{self, Plan};
use super::{Trigger, collect, index};
use crate::model::{EvidenceBundle, EvidenceKind, EvidenceRead, EvidenceStatus, Record, evidence_read};
use chrono::{DateTime, TimeDelta, Utc};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub(crate) const HEAD_SUFFIX: &str = ".head.json.gz";

fn path(session_dir: &Path, key: &str) -> PathBuf {
    index::dir_of(session_dir).join(format!("{key}{HEAD_SUFFIX}"))
}

/// The head part of `key`, when its file is there and readable.
pub(crate) fn read(session_dir: &Path, key: &str) -> Option<EvidenceBundle> {
    let f = std::fs::File::open(path(session_dir, key)).ok()?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(f).take(crate::read::MAX_LINE as u64 * 4).read_to_end(&mut bytes).ok()?;
    match evidence_read(&bytes) {
        EvidenceRead::Read(b) => Some(b),
        _ => None,
    }
}

pub(crate) fn remove(session_dir: &Path, key: &str) {
    let p = path(session_dir, key);
    if p.exists()
        && let Err(e) = std::fs::remove_file(&p)
    {
        tracing::warn!(file = %crate::session_id::journal_path(&p), error = %crate::session_id::journal_error(&p, &e), "evidence: cannot remove the head file");
    }
}

/// The keys of the head files of a session.
fn keys(session_dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(index::dir_of(session_dir)) else { return Vec::new() };
    let mut v: Vec<String> =
        rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(HEAD_SUFFIX)).map(str::to_owned)).collect();
    v.sort();
    v
}

/// Writes the head part of the outage with `onset` once. Returns its key.
pub(crate) fn write_head(session_dir: &Path, onset: DateTime<Utc>) -> io::Result<String> {
    let key = index::key_for(&index::read(session_dir)?, session_dir, EvidenceKind::Outage, onset);
    if read(session_dir, &key).is_some() {
        return Ok(key);
    }
    let to = onset + TimeDelta::seconds(FULL_AFTER_ONSET_S);
    let plan = Plan {
        key: &key,
        kind: EvidenceKind::Outage,
        from: onset - TimeDelta::seconds(BEFORE_ONSET_S),
        to,
        onset,
        end: to,
        live: None,
        head: None,
        gap_until: None,
    };
    let built = write::build(session_dir, &plan)?;
    write::put(session_dir, &format!("{key}{HEAD_SUFFIX}"), &built.gz)?;
    Ok(key)
}

/// The trigger of a head file with no index entry: a run stopped while its outage was open. It
/// ends at the last stored line before `started` (the open of this run). Its paths are the
/// interfaces of the samples of the head window (the store judges no state).
fn crashed(session_dir: &Path, key: &str, started: DateTime<Utc>) -> Option<Trigger> {
    let h = read(session_dir, key)?;
    let onset = h.window.onset;
    let end = collect::last_line_before(session_dir, h.window.from.date_naive(), started).unwrap_or(h.window.to).max(onset);
    Some(Trigger { kind: EvidenceKind::Outage, onset, end, paths: head_paths(session_dir, &h), network_caused: None, live: None })
}

/// The stored names of the paths of the head window (ADR 0018 D5 rule 2: an index entry keeps
/// them). When retention removed those day files, the names of the head samples: a MAC-form path
/// shows only its alias there (task 0486).
fn head_paths(session_dir: &Path, h: &EvidenceBundle) -> Vec<String> {
    let stored = collect::lines(session_dir, h.window.from, h.window.to);
    let mut paths: Vec<String> =
        stored.iter().filter_map(|e| if let Record::Sample(s) = &e.rec { Some(s.iface.clone()) } else { None }).collect();
    if paths.is_empty() {
        paths = h.samples.iter().filter_map(|s| s.get("iface")?.as_str().map(str::to_owned)).collect();
    }
    paths.sort();
    paths.dedup();
    paths
}

/// At open (ADR 0018 D4 rule 4 and the crash case of D2): old `pending` entries fail, the others
/// run again; a head file of a stopped run is ended; a head file whose entry is done goes.
pub(crate) fn recover(session_dir: &Path, started: DateTime<Utc>, now: DateTime<Utc>, disk_mode: bool) -> io::Result<()> {
    let idx = index::update(session_dir, |i| {
        index::expire(i, now);
        i.clone()
    })?;
    for e in idx.entries.iter().filter(|e| e.status == EvidenceStatus::Pending) {
        let end = if e.kind == EvidenceKind::Mark { e.onset } else { e.to - TimeDelta::seconds(super::limits::AFTER_END_S) };
        let t = Trigger { kind: e.kind, onset: e.onset, end, paths: e.paths.clone(), network_caused: e.network_caused, live: None };
        // The live part of the trigger is lost with its run. One failure must not stop the others.
        if let Err(e) = super::build(session_dir, &e.key, &t, now, disk_mode, None) {
            tracing::warn!(error = %e, "evidence: a pending bundle was not written at open");
        }
    }
    for key in keys(session_dir) {
        match idx.entries.iter().find(|e| e.key == key) {
            Some(e) if e.status != EvidenceStatus::Pending => remove(session_dir, &key),
            Some(_) => {}
            None => {
                if let Some(t) = crashed(session_dir, &key, started) {
                    super::process_with(session_dir, &t, now, disk_mode, Some(started))?;
                }
            }
        }
    }
    Ok(())
}

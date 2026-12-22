//! The `pending` entries that a run left in the index of a session (ADR 0018 D4): each one ends as
//! `written`, or as `not_written` with a reason. For the open of the same session ([`super::head`])
//! and for the recovery of closed sessions ([`super::closed`]).

use super::jobs::{self, Order};
use super::limits::{AFTER_END_S, BUNDLE_TARGET_BYTES};
use super::{Trigger, files, head, index};
use crate::model::{EvidenceEntry, EvidenceIndex, EvidenceKind, EvidenceRead, EvidenceStatus};
use chrono::{DateTime, TimeDelta, Utc};
use std::io;
use std::path::Path;

/// The keys of the `pending` entries of now. Ask before the wait for an earlier job: a trigger that
/// comes later has a builder of its own, with its live part.
pub(super) fn pending_keys(session_dir: &Path) -> Vec<String> {
    super::entries(session_dir).into_iter().filter(|e| e.status == EvidenceStatus::Pending).map(|e| e.key).collect()
}

/// Ends the entries `keys`. No job of the session may run: the caller waited for it, or has the only
/// one. Gives the index from before the builds.
pub(super) fn recover(session_dir: &Path, keys: &[String], now: DateTime<Utc>, disk_mode: bool, order: Order) -> io::Result<EvidenceIndex> {
    let idx = settle(session_dir, now, order)?;
    for e in idx.entries.iter().filter(|e| e.status == EvidenceStatus::Pending && keys.contains(&e.key)) {
        // The live part of the trigger is lost with its run. One failure must not stop the others.
        if let Err(e) = super::build(session_dir, &e.key, &trigger_of(e), now, disk_mode, None, order) {
            tracing::warn!(error = %e, "evidence: a bundle of an earlier run was not written; {}", super::TRIED_AGAIN);
        }
    }
    Ok(idx)
}

/// Without a build: removes the temporary files of a killed run, sets the entries whose bundle is
/// complete on the disk to `written`, and the old ones to `failed`. The head files of these go.
pub(super) fn settle(session_dir: &Path, now: DateTime<Utc>, order: Order) -> io::Result<EvidenceIndex> {
    let _turn = jobs::turn(order); // no build writes a temporary file now
    index::remove_temp_files(session_dir);
    let (before, complete) = (pending_keys(session_dir), complete(session_dir));
    let idx = index::update(session_dir, |i| {
        for (key, bytes) in &complete {
            index::finish(i, key, &index::Outcome::Written { bytes: *bytes, over_target: *bytes > BUNDLE_TARGET_BYTES as u64 }, now);
        }
        index::expire(i, session_dir, now);
        i.clone()
    })?;
    for e in idx.entries.iter().filter(|e| e.status != EvidenceStatus::Pending && before.contains(&e.key)) {
        head::remove(session_dir, &e.key);
    }
    Ok(idx)
}

/// The `pending` entries whose bundle file is there: a crash came between the file and the index. The
/// file is renamed to its name when it is complete, and it has the `live` part that a new build has
/// not. Gives the key and the length.
fn complete(session_dir: &Path) -> Vec<(String, u64)> {
    let pending = super::entries(session_dir).into_iter().filter(|e| e.status == EvidenceStatus::Pending);
    let length = |e: &EvidenceEntry| match files::read_bundle(session_dir, &e.key) {
        Ok(Some(EvidenceRead::Read(b))) if b.key == e.key && b.window.onset == e.onset => {
            std::fs::metadata(index::dir_of(session_dir).join(format!("{}.json.gz", e.key))).ok().map(|m| m.len())
        }
        _ => None,
    };
    pending.filter_map(|e| length(&e).map(|n| (e.key, n))).collect()
}

fn trigger_of(e: &EvidenceEntry) -> Trigger {
    let end = if e.kind == EvidenceKind::Mark { e.onset } else { e.to - TimeDelta::seconds(AFTER_END_S) };
    Trigger { kind: e.kind, onset: e.onset, end, paths: e.paths.clone(), network_caused: e.network_caused, live: None }
}

//! The bundle rules of a retention pass (task 0326 round 2d; ADR 0013 D3 steps 4.2 to 4.5, D7;
//! ADR 0018 D1 rule 4). The pass reads `<session>/evidence/index.json` and the `read/<key>` marks
//! only: it never opens a bundle file and never writes the index (its one writer is
//! `evidence::index`). A deleted bundle keeps its index entry; the next pass skips it because its
//! file is gone.
//!
//! Rules, in the order of the pass:
//! 1. Age: read bundles older than `bundle_max_age_days`, unread ones older than
//!    `UNREAD_BUNDLE_MAX_DAYS`, only in clock state `stable` (as the day age, never capped).
//! 2. Share: while bundles take more than `bundle_share_pct` of `max_bytes`, read bundles go.
//! 3. Budget: after the unprotected days, read bundles, then unread ones.
//! 4. Free space: after the unprotected days, read bundles only.
//!
//! In each rule, bundles of incidents that are not network-caused go before the others (ADR 0018
//! D2 rule 3: absent and marks count as network-caused), then the oldest first. A bundle whose
//! onset or whose write is on the clock's today or the day before it is kept, as a day file (review
//! 0326 r3 f3: an outage of more than one day is written on its last day).
//!
//! The other files of `evidence/` (`index.json`, the `read/` marks, head files, the file of an entry
//! that is not `written`) are never deleted here; their bytes count in the budget total
//! ([`Listing::other_bytes`], review 0326 r3 f4).

use super::limits::UNREAD_BUNDLE_MAX_DAYS;
use super::plan::{Input, Plan, reference_day};
use crate::evidence::{EVIDENCE_DIR, is_read, read_index, valid_key};
use crate::model::{EvidenceKind, EvidenceRead, EvidenceStatus, RetentionDeletion, RetentionRule};
use chrono::{Days, NaiveDate};
use std::fs;
use std::path::{Path, PathBuf};

/// One written bundle of one session.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Bundle {
    pub session: String,
    pub key: String,
    /// The UTC day of the onset (ADR 0018 D2 rule 6): the day of its age.
    pub day: NaiveDate,
    /// The UTC day of `written_at`; None in an index that has no time.
    pub written: Option<NaiveDate>,
    /// The file length on disk.
    pub bytes: u64,
    /// The `read/<key>` mark is there.
    pub read: bool,
    /// Kept first (ADR 0018 D2 rule 3): network-caused, not known, or a mark.
    pub kept_first: bool,
}

/// The written bundles of the data dir.
#[derive(Default)]
pub(crate) struct Listing {
    pub bundles: Vec<Bundle>,
    /// The file of each entry of `bundles`, same index.
    pub files: Vec<PathBuf>,
    /// The bytes of the other files of the `evidence/` dirs.
    pub other_bytes: u64,
}

/// Lists the bundles with status `written` whose file is there, from the index of each session.
/// A session with no `evidence/` dir, with an index of a newer format or a broken one gives none:
/// nothing of it is deleted.
pub(crate) fn list(data_dir: &Path) -> Listing {
    let mut out = Listing::default();
    let Ok(entries) = fs::read_dir(data_dir) else {
        return out;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let session = e.path();
        if !session.join(EVIDENCE_DIR).is_dir() {
            continue;
        }
        let listed = out.bundles.len();
        add_session(&mut out, &session, &name);
        let bundle_bytes: u64 = out.bundles[listed..].iter().map(|b| b.bytes).sum();
        out.other_bytes += tree_bytes(&session.join(EVIDENCE_DIR), 2).saturating_sub(bundle_bytes);
    }
    out
}

/// The written bundles of one session whose file is there.
fn add_session(out: &mut Listing, session: &Path, name: &str) {
    let Ok(EvidenceRead::Read(idx)) = read_index(session) else {
        return;
    };
    for entry in idx.entries.iter().filter(|x| x.status == EvidenceStatus::Written && valid_key(&x.key)) {
        let path = session.join(EVIDENCE_DIR).join(format!("{}.json.gz", entry.key));
        let Ok(meta) = fs::metadata(&path) else { continue };
        out.bundles.push(Bundle {
            session: name.to_string(),
            key: entry.key.clone(),
            day: entry.onset.date_naive(),
            written: entry.written_at.map(|t| t.date_naive()),
            bytes: meta.len(),
            read: is_read(session, &entry.key),
            kept_first: entry.kind == EvidenceKind::Mark || entry.network_caused != Some(false),
        });
        out.files.push(path);
    }
}

/// The bytes of the plain files below `dir`, `depth` levels deep (`evidence/` and `read/`); a link
/// is not followed.
fn tree_bytes(dir: &Path, depth: u8) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0;
    for e in entries.flatten() {
        match e.file_type() {
            Ok(t) if t.is_file() => total += e.metadata().map_or(0, |m| m.len()),
            Ok(t) if t.is_dir() && depth > 1 => total += tree_bytes(&e.path(), depth - 1),
            _ => {}
        }
    }
    total
}

/// Unlinks one bundle file; the index entry stays (its one writer is `evidence::index`). The row
/// is marked `bundle` under every rule: `budget` and `free_space` also delete days.
pub(crate) fn unlink(b: &Bundle, file: &Path, rule: RetentionRule) -> RetentionDeletion {
    let bytes = super::scan::unlink_day(&[file.to_path_buf()]);
    tracing::info!(session = %crate::session_id::stamp_of(&b.session), key = %b.key, bytes, rule = ?rule, "retention: deleted bundle");
    RetentionDeletion { session: b.session.clone(), day: b.day, rule, bytes, bundle: true }
}

/// The onset day or the write day is the clock's today, the day before it or later.
fn protected(i: &Input, b: &Bundle) -> bool {
    i.protect.today.pred_opt().is_none_or(|y| b.day >= y || b.written.is_some_and(|w| w >= y))
}

/// The unprotected bundles that are not gone, in deletion order: read first, then not
/// network-caused first, then the oldest.
fn order(i: &Input, gone: &[bool]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..i.bundles.len()).filter(|&k| !gone[k] && !protected(i, &i.bundles[k])).collect();
    v.sort_by(|&a, &b| {
        let (x, y) = (&i.bundles[a], &i.bundles[b]);
        (!x.read, x.kept_first, x.day, &x.session, &x.key).cmp(&(!y.read, y.kept_first, y.day, &y.session, &y.key))
    });
    v
}

fn take(i: &Input, k: usize, rule: RetentionRule, gone: &mut [bool], out: &mut Plan) -> u64 {
    gone[k] = true;
    out.bundles.push((k, rule));
    i.bundles[k].bytes
}

/// The bytes of the bundles that stay.
pub(super) fn left(i: &Input, gone: &[bool]) -> u64 {
    i.bundles.iter().zip(gone).filter(|(_, g)| !**g).map(|(b, _)| b.bytes).sum()
}

/// Rule 1. With the age of the clock state not allowed, the old bundles wait
/// (`Plan::bundle_age_waits`).
pub(super) fn age(i: &Input, gone: &mut [bool], out: &mut Plan) {
    let reference = reference_day(i.protect.today, i.newest);
    let limit = |b: &Bundle| if b.read { i.cfg.bundle_max_age_days } else { UNREAD_BUNDLE_MAX_DAYS };
    let old = |b: &Bundle| {
        let max = limit(b);
        max > 0 && reference.checked_sub_days(Days::new(u64::from(max))).is_some_and(|cut| b.day < cut)
    };
    for k in order(i, gone).into_iter().filter(|&k| old(&i.bundles[k])) {
        if i.age.bundles {
            take(i, k, RetentionRule::BundleAge, gone, out);
        } else {
            out.bundle_age_waits = true;
        }
    }
}

/// Rule 2: read bundles only; with no `max_bytes`, no share limit (ADR 0013 D7).
pub(super) fn share(i: &Input, gone: &mut [bool], out: &mut Plan) {
    if i.cfg.max_bytes == 0 {
        return;
    }
    let cap = u64::try_from(u128::from(i.cfg.max_bytes) * u128::from(i.cfg.bundle_share_pct) / 100).unwrap_or(u64::MAX);
    let mut total = left(i, gone);
    for k in order(i, gone).into_iter().filter(|&k| i.bundles[k].read) {
        if total <= cap {
            break;
        }
        total -= take(i, k, RetentionRule::BundleShare, gone, out);
    }
}

/// Rule 3: called after the day files; `total` is the budget size so far. Returns it after.
pub(super) fn budget(i: &Input, gone: &mut [bool], out: &mut Plan, mut total: u64) -> u64 {
    for k in order(i, gone) {
        if total <= i.cfg.max_bytes {
            break;
        }
        total -= take(i, k, RetentionRule::Budget, gone, out);
    }
    total
}

/// Rule 4: called after the day files with the bytes freed so far; read bundles only.
pub(super) fn free_space(i: &Input, gone: &mut [bool], out: &mut Plan, need: u64, mut freed: u64) {
    for k in order(i, gone).into_iter().filter(|&k| i.bundles[k].read) {
        if freed >= need {
            break;
        }
        freed += take(i, k, RetentionRule::FreeSpace, gone, out);
    }
}

#[cfg(test)]
#[path = "bundles_tests.rs"]
mod tests;

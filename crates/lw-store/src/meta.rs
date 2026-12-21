//! The one change of `meta.json` after a session opened: the targets that the run filled (task
//! 0446). Only the writer task of the session writes here, so the file has one writer.

use crate::model::PathTarget;
use crate::{META_FILE, read, write_atomic};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tokio::sync::watch;

/// The targets that wait for `meta.json`. A producer replaces the value and never waits; the writer
/// takes the newest one, so two fills at one moment give one write that has both.
pub(crate) struct TargetUpdates {
    dir: PathBuf,
    rx: watch::Receiver<Vec<PathTarget>>,
}

impl TargetUpdates {
    /// The sender for the handles, and the updates of the session in `dir`.
    pub(crate) fn channel(dir: PathBuf) -> (watch::Sender<Vec<PathTarget>>, Self) {
        let (tx, rx) = watch::channel(Vec::new());
        (tx, Self { dir, rx })
    }

    /// Waits for a new value. False when no handle is left.
    pub(crate) async fn changed(&mut self) -> bool {
        self.rx.changed().await.is_ok()
    }

    /// Writes the newest value, off the async threads. An error is logged and the measurement goes
    /// on: the next start of this session fills the targets again.
    pub(crate) async fn save(&mut self) {
        let targets = self.rx.borrow_and_update().clone();
        if targets.is_empty() {
            return;
        }
        let dir = self.dir.clone();
        match tokio::task::spawn_blocking(move || write_targets(&dir, &targets)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!(error = %format!("{e:#}"), "store: the targets did not reach meta.json"),
            Err(e) => tracing::error!(error = %e, "store: the meta.json step failed"),
        }
    }
}

/// Puts `targets` in the stored meta and keeps everything else, also a field that this version does
/// not know. No write when the file has these values already.
fn write_targets(dir: &Path, targets: &[PathTarget]) -> anyhow::Result<()> {
    let path = dir.join(META_FILE);
    let stored: Value =
        read::read_json_file(&path).ok_or_else(|| anyhow::anyhow!("cannot read {}", crate::session_id::journal_path(&path)))?;
    let mut meta = stored.clone();
    let object = meta.as_object_mut().ok_or_else(|| anyhow::anyhow!("{} is not a JSON object", crate::session_id::journal_path(&path)))?;
    let list = object.entry("targets").or_insert_with(|| Value::Array(Vec::new()));
    let list =
        list.as_array_mut().ok_or_else(|| anyhow::anyhow!("`targets` in {} is not a list", crate::session_id::journal_path(&path)))?;
    for target in targets {
        merge(list, serde_json::to_value(target)?);
    }
    if meta != stored {
        write_atomic(&path, &serde_json::to_vec_pretty(&meta)?)?;
    }
    Ok(())
}

/// Puts the fields of `new` over the stored entry of its path. Nothing stored is removed: a field or
/// a path that `new` does not have stays.
fn merge(list: &mut Vec<Value>, new: Value) {
    match (list.iter_mut().find(|old| old["iface"] == new["iface"]).and_then(Value::as_object_mut), new) {
        (Some(old), Value::Object(new)) => old.extend(new),
        (_, new) => list.push(new),
    }
}

/// Longest name of a session directory (bytes): room for `-<n>`, a file system takes 255.
const MAX_SESSION_NAME: usize = 128;

/// The name of a session directory: letters, digits, `-`, `_` and `.`, not hidden, at most
/// [`MAX_SESSION_NAME`]. The error goes to the journal, so it does not show the name: it holds the
/// point, a place in the home (task 0563).
pub(crate) fn validate_session_name(s: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !s.is_empty()
            && s.len() <= MAX_SESSION_NAME
            && !s.starts_with('.')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')),
        "invalid session name of {} characters: use letters, digits, '-', '_' or '.', not '.' first, at most {MAX_SESSION_NAME} \
         characters (the name holds the point)",
        s.chars().count()
    );
    Ok(())
}

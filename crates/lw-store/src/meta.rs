//! The one change of `meta.json` after a session opened: what the run learned later, the targets
//! that it filled (task 0446) and the adapters that it read (task 0662). Only the writer task of
//! the session writes here, so the file has one writer.

use crate::model::{AdapterId, PathTarget};
use crate::{META_FILE, read, write_atomic};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use tokio::sync::watch;

/// The most entries of `adapters` for one path, in `meta.json` and in memory (task 0698). A path gets a
/// new one for each run and each change of its adapter, so a real session has a few; a host that
/// changes one all day must not fill `meta.json`, and takes no entry of another path.
const MAX_PER_PATH: usize = 64;

/// What the run gives for `meta.json`: the newest targets, and the adapters of this run in order.
#[derive(Debug, Default)]
pub(crate) struct MetaFill {
    pub(crate) targets: Vec<PathTarget>,
    /// Each with its number in this run.
    pub(crate) adapters: Vec<(u64, AdapterId)>,
    /// The number of the next adapter.
    next: u64,
}

impl MetaFill {
    /// Adds `new` when it is the first of its path in this run, or has other values than the last
    /// one. False: nothing was added.
    pub(crate) fn add_adapter(&mut self, new: AdapterId) -> bool {
        let of_path: Vec<usize> = (0..self.adapters.len()).filter(|&i| self.adapters[i].1.iface == new.iface).collect();
        if of_path.last().is_some_and(|&last| self.adapters[last].1.same_values(&new)) {
            return false;
        }
        if of_path.len() >= MAX_PER_PATH {
            self.adapters.remove(of_path[0]);
        }
        self.adapters.push((self.next, new));
        self.next += 1;
        true
    }
}

/// The values that wait for `meta.json`. A producer changes the value and never waits; the writer
/// takes the newest one, so two fills at one moment give one write that has both.
pub(crate) struct MetaUpdates {
    dir: PathBuf,
    rx: watch::Receiver<MetaFill>,
    /// The adapters with a lower number are in `meta.json`.
    adapters_saved: u64,
}

impl MetaUpdates {
    /// The sender for the handles, and the updates of the session in `dir`.
    pub(crate) fn channel(dir: PathBuf) -> (watch::Sender<MetaFill>, Self) {
        let (tx, rx) = watch::channel(MetaFill::default());
        (tx, Self { dir, rx, adapters_saved: 0 })
    }

    /// Waits for a new value. False when no handle is left.
    pub(crate) async fn changed(&mut self) -> bool {
        self.rx.changed().await.is_ok()
    }

    /// Writes the newest values, off the async threads. An error is logged and the measurement goes
    /// on: the next save, or the next start of this session, writes them again.
    pub(crate) async fn save(&mut self) {
        let (targets, adapters, next) = {
            let fill = self.rx.borrow_and_update();
            let new = fill.adapters.iter().filter(|(n, _)| *n >= self.adapters_saved);
            (fill.targets.clone(), new.map(|(_, a)| a.clone()).collect::<Vec<_>>(), fill.next)
        };
        if targets.is_empty() && adapters.is_empty() {
            return;
        }
        let dir = self.dir.clone();
        match tokio::task::spawn_blocking(move || write_fill(&dir, &targets, &adapters)).await {
            Ok(Ok(())) => self.adapters_saved = next,
            Ok(Err(e)) => tracing::warn!(error = %format!("{e:#}"), "store: the targets or the adapters did not reach meta.json"),
            Err(e) => tracing::error!(error = %e, "store: the meta.json step failed"),
        }
    }
}

/// Puts `targets` and `adapters` in the stored meta and keeps everything else, also a field that
/// this version does not know. No write when the file has these values already.
fn write_fill(dir: &Path, targets: &[PathTarget], adapters: &[AdapterId]) -> anyhow::Result<()> {
    let path = dir.join(META_FILE);
    let stored: Value =
        read::read_json_file(&path).ok_or_else(|| anyhow::anyhow!("cannot read {}", crate::session_id::journal_path(&path)))?;
    let mut meta = stored.clone();
    let object = meta.as_object_mut().ok_or_else(|| anyhow::anyhow!("{} is not a JSON object", crate::session_id::journal_path(&path)))?;
    if !targets.is_empty() {
        let list = list_of(object, "targets", &path)?;
        for target in targets {
            merge(list, serde_json::to_value(target)?);
        }
    }
    if !adapters.is_empty() {
        let list = list_of(object, "adapters", &path)?;
        for adapter in adapters {
            add_adapter(list, adapter)?;
        }
    }
    if meta != stored {
        write_atomic(&path, &serde_json::to_vec_pretty(&meta)?)?;
    }
    Ok(())
}

/// The list `name` of the stored meta; a meta without it gets an empty one.
fn list_of<'a>(object: &'a mut Map<String, Value>, name: &str, path: &Path) -> anyhow::Result<&'a mut Vec<Value>> {
    let list = object.entry(name).or_insert_with(|| Value::Array(Vec::new()));
    list.as_array_mut().ok_or_else(|| anyhow::anyhow!("`{name}` in {} is not a list", crate::session_id::journal_path(path)))
}

/// Adds `new`, also when it repeats the last entry of its path: it is then the first read of a run, and
/// its time tells a reader that this run confirmed the adapter. A stored entry is never changed: also
/// a value that was not read before is no proof of the adapter of that time.
fn add_adapter(list: &mut Vec<Value>, new: &AdapterId) -> anyhow::Result<()> {
    list.push(serde_json::to_value(new)?);
    loop {
        let of_path: Vec<usize> = (0..list.len()).filter(|&i| list[i]["iface"] == new.iface.as_str()).collect();
        if of_path.len() <= MAX_PER_PATH {
            return Ok(());
        }
        // An old confirmation goes first, so a host that restarts often keeps its real changes. `new` stays.
        let mut pairs = of_path.windows(2).take(of_path.len() - 2);
        let repeat = pairs.find(|w| repeats(&list[w[0]], &list[w[1]])).map(|w| w[1]);
        list.remove(repeat.unwrap_or(of_path[0]));
    }
}

/// Whether two stored entries differ in their time only. A field that this version does not know counts too.
fn repeats(a: &Value, b: &Value) -> bool {
    let (mut a, b) = (a.clone(), b);
    a["since"] = b["since"].clone();
    a == *b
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

//! The task of the target watch. It owns `TargetWatch` and reads a bounded queue. The producer
//! (`security_loop`, one read per path every 5 s) uses `try_send`, so the watch never blocks or
//! delays a tick: a full queue drops the observation, and the next read comes 5 s later.

use super::{Observation, TargetWatch, WatchTap};
use crate::Ctx;
use crate::model::{EventKind, NetworkChange, NetworkFingerprint, PathTarget, iface_alias};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tracing::warn;

/// Room in the queue: one read per path every 5 s; the watch reads at once, so 64 is far more than
/// a busy minute needs.
const QUEUE: usize = 64;

/// The network a session measures: the host fingerprint and the queue of the target watch. It is
/// the `fingerprint` field of `Ctx`, so the tasks that read the network reach both.
#[derive(Clone, Default)]
pub(crate) struct NetworkView {
    pub(crate) fp: Arc<Mutex<NetworkFingerprint>>,
    watch: Option<mpsc::Sender<Observation>>,
    /// The watch itself, so a reader gets the match of its read at once (task 0498).
    state: Option<Arc<Mutex<TargetWatch>>>,
}

impl NetworkView {
    /// Gives one observation to the watch and returns whether it is on the LAN of the session
    /// target of its path ([`TargetWatch::on_session_lan`]). Never waits on the queue: with a full
    /// or closed queue the observation is dropped. With no watch it is false.
    pub(crate) fn observe(&self, obs: Observation) -> bool {
        let now = self.state.as_ref().is_some_and(|w| lock(w).on_session_lan(&obs));
        if let Some(tx) = &self.watch {
            let _ = tx.try_send(obs);
        }
        now
    }
}

fn lock(w: &Mutex<TargetWatch>) -> std::sync::MutexGuard<'_, TargetWatch> {
    w.lock().unwrap_or_else(|e| e.into_inner())
}

/// The state of the watch task. It is shared, so a restarted task keeps the counts and the split.
pub(crate) struct WatchTask {
    rx: mpsc::Receiver<Observation>,
    watch: Arc<Mutex<TargetWatch>>,
    split: Option<oneshot::Sender<NetworkChange>>,
}

/// The parts of one session's watch: the view for `Ctx`, the task state, and the end signal.
pub(crate) struct WatchParts {
    pub(crate) view: NetworkView,
    pub(crate) task: Arc<tokio::sync::Mutex<WatchTask>>,
    pub(crate) split: oneshot::Receiver<NetworkChange>,
}

/// Makes the watch of a session with the start `targets`, and puts its queue in `tap`.
pub(crate) fn watch_parts(targets: Vec<PathTarget>, fp: NetworkFingerprint, tap: &WatchTap) -> WatchParts {
    let (tx, rx) = mpsc::channel(QUEUE);
    let (split_tx, split) = oneshot::channel();
    tap.set(tx.clone());
    let watch = Arc::new(Mutex::new(TargetWatch::new(targets)));
    let task = WatchTask { rx, watch: watch.clone(), split: Some(split_tx) };
    let view = NetworkView { fp: Arc::new(Mutex::new(fp)), watch: Some(tx), state: Some(watch) };
    WatchParts { view, task: Arc::new(tokio::sync::Mutex::new(task)), split }
}

/// Reads observations until the session stops. A fill goes to `meta.json`. A confirmed change writes the `network_change` event
/// and tells `run_session` once; the session then ends with `network_changed`.
pub(crate) async fn watch_loop(ctx: Ctx, task: Arc<tokio::sync::Mutex<WatchTask>>) -> anyhow::Result<()> {
    let mut task = task.lock().await;
    let mut stop = ctx.shutdown.clone();
    while !ctx.stopping() {
        tokio::select! {
            obs = task.rx.recv() => match obs {
                Some(o) => task.take(o, &ctx),
                None => return Ok(()),
            },
            r = stop.changed() => if r.is_err() { return Ok(()) },
        }
    }
    Ok(())
}

impl WatchTask {
    /// Takes the observations in the queue now (tests drive the watch with no running task).
    #[cfg(test)]
    pub(crate) fn take_queued(&mut self, ctx: &Ctx) {
        while let Ok(o) = self.rx.try_recv() {
            self.take(o, ctx);
        }
    }

    fn take(&mut self, obs: Observation, ctx: &Ctx) {
        let (change, filled) = {
            let mut watch = lock(&self.watch);
            (watch.observe(obs), watch.take_filled())
        };
        // So that the next start compares with the filled values too. Never blocks.
        if let Some(targets) = filled {
            ctx.store.set_targets(targets);
        }
        let Some(change) = change else { return };
        warn!(iface = %iface_alias(&change.iface), step = ?change.step, "the path joined another network: the session ends");
        ctx.emit(EventKind::NetworkChange(change.clone()));
        // The receiver is gone when the session already ends for another reason: nothing to do.
        if let Some(tx) = self.split.take() {
            let _ = tx.send(change);
        }
    }
}

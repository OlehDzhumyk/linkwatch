//! The trace task of a run (task 0226, docs/design/path-trace.md §2.5): it takes the requests of
//! the tick loop from a queue of [`TRACE_QUEUE`] entries and runs one trace or PMTU probe at a time
//! over all paths, at level `deep` only. The tick loop never waits: a full queue drops the request
//! ([`TraceQueue::offer`]). Log lines hold the interface alias, the stop and counts, never an address.

use super::*;
use crate::tick::trace_trigger::{TraceJob, TraceRequest};
use lw_sense::probe::trace_class::HopCtx;
use lw_sense::probe::{pmtu, trace};
use std::future::Future;

pub(crate) use crate::tick::TRACE_QUEUE;

/// Dropped requests that no counters line holds yet (spec §2.5 `trace_dropped`, review 0226 f4):
/// the counters task takes them into its next line (`counters.host.trace_dropped`). A static, so
/// the tick loop and the counters task need no shared handle; one run at a time per process.
/// A drop in the last 10 s (`EVERY`) of a session waits for the next counters line, which can
/// belong to the next session of the same process (a network change switches the session): the
/// sum over the sessions is right, the count of one session can be short by those drops (review 0483 r1 f4).
pub(crate) static TRACE_DROPPED: AtomicU64 = AtomicU64::new(0);

/// The sending side of the queue, kept by the tick loop.
pub(crate) struct TraceQueue {
    tx: mpsc::Sender<TraceRequest>,
    /// Requests dropped because the queue was full, in this tick loop: the count of the log line.
    pub(crate) dropped: u64,
    /// Where each drop is also counted for the session.
    not_stored: &'static AtomicU64,
}

impl TraceQueue {
    pub(crate) fn new(tx: mpsc::Sender<TraceRequest>) -> Self {
        Self::counting(tx, &TRACE_DROPPED)
    }

    /// A queue that counts its drops for the session in `not_stored`.
    pub(crate) fn counting(tx: mpsc::Sender<TraceRequest>, not_stored: &'static AtomicU64) -> Self {
        Self { tx, dropped: 0, not_stored }
    }

    /// Gives `req` to the trace task without a wait. False: the queue was full (the request is
    /// dropped and counted, no retry) or the task is gone.
    pub(crate) fn offer(&mut self, req: TraceRequest) -> bool {
        match self.tx.try_send(req) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(r)) => {
                self.dropped += 1;
                self.not_stored.fetch_add(1, Ordering::Relaxed); // one atomic add: no wait in the tick
                warn!(iface = %iface_alias(&r.iface), trace_dropped = self.dropped, "trace queue full; request dropped");
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        }
    }

    /// The trace task ended (a panic): the tick loop starts a new one.
    pub(crate) fn closed(&self) -> bool {
        self.tx.is_closed()
    }
}

/// Whether a request taken from the queue still runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    Run,
    /// `deep` ended while the request waited: drop it.
    Skip,
    /// The run stops: the task ends.
    Stop,
}

/// Takes the requests one at a time; `gate` is read for each, `run` runs one to its end.
pub(crate) async fn serve<F, Fut>(mut rx: mpsc::Receiver<TraceRequest>, gate: impl Fn() -> Gate, mut run: F)
where
    F: FnMut(TraceRequest) -> Fut,
    Fut: Future<Output = ()>,
{
    while let Some(req) = rx.recv().await {
        match gate() {
            Gate::Run => run(req).await,
            Gate::Skip => {}
            Gate::Stop => return,
        }
    }
}

/// The gate of a run: stop on a stop request, skip when `deep` is not in force.
fn gate_of(ctx: &Ctx) -> Gate {
    if ctx.stopping() {
        Gate::Stop
    } else if ctx.evidence.deep() {
        Gate::Run
    } else {
        Gate::Skip
    }
}

/// The task: [`serve`] with the probes of `lw-sense`.
pub(crate) async fn trace_loop(ctx: Ctx, rx: mpsc::Receiver<TraceRequest>) {
    let c = ctx.clone();
    serve(rx, move || gate_of(&c), |req| run_one(ctx.clone(), req)).await;
}

/// The first configured internet target of the path that is IPv4 (spec §3 item 1).
fn first_target(cfg: &Config) -> Option<Ipv4Addr> {
    cfg.targets.internet.iter().copied().find_map(as_v4)
}

/// Runs one request and writes its events.
pub(super) async fn run_one(ctx: Ctx, req: TraceRequest) {
    let link = link::read_with(&req.iface, false);
    // An unread link names no gateway and no subnet: the trace shows its hops without these roles.
    let gateway = ctx.cfg.targets.gateway.and_then(as_v4).or(link.as_ref().and_then(|l| l.gateway));
    let cancel = {
        let c = ctx.clone();
        move || c.stopping() || !c.evidence.deep()
    };
    let target = first_target(&ctx.cfg);
    match req.job {
        TraceJob::Trace { trigger, onset, state } => {
            let Some(target) = target else {
                info!(iface = %iface_alias(&req.iface), "path trace skipped: no IPv4 internet target");
                return;
            };
            let hops = HopCtx { gateway, subnet: link.as_ref().and_then(|l| l.ipv4.zip(l.prefix_len)), isp_hop: ctx.isp().addr() };
            let out = trace::trace(&req.iface, target, &hops, &cancel).await;
            let (shown, hops) = (iface_alias(&req.iface), out.hops.len());
            info!(iface = %shown, ?trigger, stop = ?out.stop, error = out.error, hops, packets = out.packets, "path trace");
            ctx.emit(EventKind::PathTrace(trace_event(req.iface, trigger, onset, state, target, out)));
        }
        TraceJob::Pmtu(trigger) => {
            for (role, dst) in [(PmtuRole::Gateway, gateway), (PmtuRole::Internet, target)] {
                let Some(dst) = dst else { continue };
                if cancel() {
                    return;
                }
                let out = pmtu::probe(&req.iface, dst, &cancel).await;
                log_pmtu(&req.iface, trigger, role, &out);
                ctx.emit(EventKind::Pmtu(pmtu_event(req.iface.clone(), trigger, role, out)));
            }
        }
    }
}

/// The journal line of one PMTU probe.
pub(super) fn log_pmtu(iface: &str, trigger: PmtuTrigger, role: PmtuRole, out: &pmtu::PmtuOutcome) {
    info!(iface = %iface_alias(iface), ?trigger, ?role, rows = out.sizes.len(), error = out.error, "path mtu probe");
}

/// The `path_trace` event of one trace.
pub(crate) fn trace_event(
    iface: String,
    trigger: TraceTrigger,
    onset: Option<chrono::DateTime<chrono::Utc>>,
    state: Option<PathState>,
    target: Ipv4Addr,
    out: trace::TraceOutcome,
) -> PathTrace {
    PathTrace {
        iface,
        trigger,
        onset,
        state,
        target,
        stop: out.stop,
        duration_ms: out.duration_ms,
        hops: out.hops,
        error: out.error.map(String::from),
    }
}

/// The `pmtu` event of one probe of one target; a socket error keeps its code (review 0226 f5).
pub(crate) fn pmtu_event(iface: String, trigger: PmtuTrigger, target_role: PmtuRole, out: pmtu::PmtuOutcome) -> PmtuEvent {
    PmtuEvent { iface, trigger, target_role, sizes: out.sizes, error: out.error.map(String::from) }
}

#[cfg(test)]
#[path = "trace_task_tests.rs"]
mod tests;

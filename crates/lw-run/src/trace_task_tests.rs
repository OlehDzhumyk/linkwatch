//! Spec §2.5 and §7: the tick loop never waits for a trace (a full queue drops and counts), the task
//! runs one request at a time, and a request that waited past the end of `deep` does not run.

use super::*;
use std::sync::atomic::AtomicUsize;

fn req(iface: &str) -> TraceRequest {
    TraceRequest { iface: iface.into(), job: TraceJob::Trace { trigger: TraceTrigger::Baseline, onset: None, state: None } }
}

/// Spec §7 "channel full": the request is dropped, `trace_dropped` + 1, no retry. `offer` is not
/// async: the tick loop cannot wait on it.
#[test]
fn a_full_queue_drops_and_counts() {
    let (tx, _rx) = mpsc::channel(TRACE_QUEUE);
    let mut q = TraceQueue::new(tx);
    let took: Vec<bool> = (0..6).map(|i| q.offer(req(&format!("p{i}")))).collect();
    assert_eq!(took, [true, true, true, true, false, false]);
    assert_eq!(q.dropped, 2);
    assert!(!q.closed());
}

#[test]
fn a_gone_task_is_seen() {
    let (tx, rx) = mpsc::channel(TRACE_QUEUE);
    drop(rx);
    let mut q = TraceQueue::new(tx);
    assert!(q.closed());
    assert!(!q.offer(req("eth0")));
    assert_eq!(q.dropped, 0, "not a full queue");
}

/// Spec §7 "both paths fail at the same second": two requests, run one after the other.
#[tokio::test]
async fn one_request_at_a_time() {
    let (tx, rx) = mpsc::channel(TRACE_QUEUE);
    tx.try_send(req("eth0")).unwrap();
    tx.try_send(req("wlo1")).unwrap();
    drop(tx);
    let busy = Arc::new(AtomicUsize::new(0));
    let log = Arc::new(Mutex::new(Vec::new()));
    serve(
        rx,
        || Gate::Run,
        |r| {
            let (busy, log) = (busy.clone(), log.clone());
            async move {
                assert_eq!(busy.fetch_add(1, Ordering::SeqCst), 0, "a second trace started while one ran");
                tokio::time::sleep(Duration::from_millis(5)).await;
                log.lock().unwrap().push(r.iface);
                busy.fetch_sub(1, Ordering::SeqCst);
            }
        },
    )
    .await;
    assert_eq!(*log.lock().unwrap(), ["eth0", "wlo1"]);
}

/// Spec §9 item 3: a request that waited in the queue while `deep` ended does not run; a stop ends
/// the task.
#[tokio::test]
async fn the_gate_skips_after_deep_and_stops_on_a_stop() {
    let (tx, rx) = mpsc::channel(TRACE_QUEUE);
    for i in ["a", "b", "c", "d"] {
        tx.try_send(req(i)).unwrap();
    }
    let gates = Mutex::new(vec![Gate::Run, Gate::Skip, Gate::Stop, Gate::Run].into_iter());
    let ran = Arc::new(Mutex::new(Vec::new()));
    let r2 = ran.clone();
    serve(
        rx,
        || gates.lock().unwrap().next().unwrap_or(Gate::Stop),
        move |r| {
            r2.lock().unwrap().push(r.iface);
            async {}
        },
    )
    .await;
    assert_eq!(*ran.lock().unwrap(), ["a"]);
}

#[test]
fn the_event_holds_the_outcome() {
    let out = trace::TraceOutcome { stop: TraceStop::Silent, duration_ms: 4100, hops: vec![], packets: 15 };
    let at = chrono::Utc::now();
    let ev = trace_event("eth0".into(), TraceTrigger::Incident, Some(at), Some(PathState::WanDown), Ipv4Addr::new(9, 9, 9, 9), out);
    assert_eq!((ev.stop, ev.duration_ms, ev.onset, ev.state), (TraceStop::Silent, 4100, Some(at), Some(PathState::WanDown)));
    let line = serde_json::to_value(EventKind::PathTrace(ev)).unwrap();
    assert_eq!(line["kind"], "path_trace");
    assert_eq!(line["trigger"], "incident");
}

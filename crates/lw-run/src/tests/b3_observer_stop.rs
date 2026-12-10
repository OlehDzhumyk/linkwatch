//! Task 0437 item 2: a run that is dropped closes the stop channel without a stop. Each kind of
//! observer loop then ends: a loop on a blocking thread that asks `Ctx::stopping`, an async loop
//! that sleeps with `sleep_or_stop`, and an async loop that waits with `wait_for`. A test fails
//! after its limit, it does not hang: a blocking loop runs on a thread that nothing joins.

use super::*;
use crate::fs_network_facts::ctx_on;

/// A loop that ends by itself ends in well under a second; the limit allows a slow CI host.
const LIMIT: Duration = Duration::from_secs(5);

/// A `Ctx` on the wired path `eth0` whose stop channel is closed, as after a dropped run.
async fn dropped_run(dir: &std::path::Path) -> Ctx {
    let (ctx, stop) = ctx_on(dir, &["eth0"], Config::default()).await;
    drop(stop);
    ctx
}

/// Runs `body` on a thread of its own; true when it ends within [`LIMIT`].
fn ends_on_a_thread(body: impl FnOnce() + Send + 'static) -> bool {
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        body();
        let _ = done.send(());
    });
    ended.recv_timeout(LIMIT).is_ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_observer_loop_kind_ends_when_the_run_is_dropped() {
    let d = tempfile::tempdir().unwrap();
    let ctx = dropped_run(d.path()).await;
    assert!(ctx.stopping(), "a closed stop channel is a stop");
    let c = ctx.clone();
    assert!(ends_on_a_thread(move || drop(host_blocking(c))), "blocking: the host loop (sleep_blocking_until_stop)");
    let c = ctx.clone();
    assert!(ends_on_a_thread(move || drop(wifi_blocking(c))), "blocking: a Wi-Fi loop that waits for a Wi-Fi path");
    let lan = tokio::time::timeout(LIMIT, lan_loop(ctx.clone())).await;
    assert!(lan.is_ok(), "async: the LAN loop (sleep_or_stop)");
    let counters = tokio::time::timeout(LIMIT, counters_task::counters_loop(ctx.clone())).await;
    assert!(counters.is_ok(), "async: the counters loop (wait_for)");
}

//! docs/FAILURE-SCENARIOS.md E2: the tick loop hangs, so the heartbeat task must not feed the
//! systemd watchdog and systemd restarts the monitor. The test seam in `heartbeat_loop` counts the
//! feeds in this thread; no systemd and no `NOTIFY_SOCKET` are needed.

use super::*;
use crate::clock::mono_ns;
use crate::fs_network_facts::ctx_on;
use std::cell::Cell;
use std::sync::atomic::Ordering;

thread_local! {
    static FEEDS: Cell<u32> = const { Cell::new(0) };
}

/// The watchdog feed of `heartbeat_loop` in a test build (instead of `sd_notify::notify`).
pub(super) fn fed() {
    FEEDS.with(|n| n.set(n.get() + 1));
}

/// How long the tick loop has been silent when the watchdog must stay unfed (the loop's limit is
/// 15 s).
const STALL_NS: u64 = 60_000_000_000;

/// One round of `heartbeat_loop`: the stop is set first, so the loop reads its state once and
/// returns. Gives the feeds of that round.
async fn feeds_in_one_round(ctx: Ctx, stop: &watch::Sender<bool>) -> u32 {
    FEEDS.with(|n| n.set(0));
    stop.send(true).unwrap();
    heartbeat_loop(ctx).await.unwrap();
    FEEDS.with(Cell::get)
}

#[tokio::test]
async fn fs_e02_the_watchdog_is_fed_only_while_the_tick_loop_and_the_store_are_alive() {
    let up = mono_ns();
    assert!(up > STALL_NS, "the test host booted less than a minute ago");

    // The tick loop ticked just now: fed.
    let d = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(d.path(), &["lo"], Default::default()).await;
    ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
    assert_eq!(feeds_in_one_round(ctx, &stop).await, 1, "a running monitor must feed the watchdog");

    // The tick loop made its last tick a minute ago: not fed, systemd restarts the monitor.
    let d = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(d.path(), &["lo"], Default::default()).await;
    ctx.last_tick_mono.store(mono_ns() - STALL_NS, Ordering::Relaxed);
    assert_eq!(feeds_in_one_round(ctx, &stop).await, 0, "a hung tick loop must not feed the watchdog");

    // The tick loop is fine but the store writer stopped: not fed.
    let d = tempfile::tempdir().unwrap();
    let (ctx, stop) = ctx_on(d.path(), &["lo"], Default::default()).await;
    ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    assert!(!ctx.store.writer_alive(), "the writer must be stopped");
    assert_eq!(feeds_in_one_round(ctx, &stop).await, 0, "a dead store writer must not feed the watchdog");
}

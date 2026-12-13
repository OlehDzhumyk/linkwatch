//! docs/FAILURE-SCENARIOS.md E2: the tick loop hangs, so the heartbeat task must not feed the
//! systemd watchdog and systemd restarts the monitor. The test seam in `heartbeat_loop` counts the
//! feeds in this thread; no systemd and no `NOTIFY_SOCKET` are needed.

use super::*;
use crate::clock::mono_ns;
use crate::fs_network_facts::ctx_on;
use std::cell::Cell;
use std::path::Path;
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

/// What `heartbeat_loop` did in `secs` of paused time: the 10 s windows without a feed, and the
/// heartbeat records it wrote. `stalled`: the tick loop made its last tick a minute ago.
async fn run_for(heartbeat_s: u64, secs: u64, stalled: bool) -> (Vec<u64>, usize) {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.intervals.heartbeat_s = heartbeat_s;
    let (ctx, stop) = ctx_on(d.path(), &["lo"], cfg).await;
    let last = if stalled { mono_ns() - STALL_NS } else { mono_ns() };
    ctx.last_tick_mono.store(last, Ordering::Relaxed);
    FEEDS.with(|n| n.set(0));
    tokio::time::pause();
    let run = tokio::spawn(heartbeat_loop(ctx.clone()));
    let mut unfed = Vec::new();
    for w in 0..secs / FEED_WINDOW_S {
        let before = FEEDS.with(Cell::get);
        // Small steps: each lets the loop run before the clock moves on.
        for _ in 0..FEED_WINDOW_S * 10 {
            tokio::time::advance(Duration::from_millis(100)).await;
            tokio::task::yield_now().await;
        }
        if FEEDS.with(Cell::get) == before {
            unfed.push(w * FEED_WINDOW_S);
        }
    }
    (unfed, stop_and_count(ctx, &stop, run, d.path()).await)
}

/// Stops a paused-time `heartbeat_loop`, closes the store and counts the heartbeat records.
async fn stop_and_count(ctx: Ctx, stop: &watch::Sender<bool>, run: tokio::task::JoinHandle<anyhow::Result<()>>, root: &Path) -> usize {
    stop.send(true).unwrap();
    run.await.unwrap().unwrap();
    tokio::time::resume();
    (*ctx.store).clone().close(serde_json::json!({})).await.unwrap();
    let dir = root.join("facts");
    Stream::ALL.iter().flat_map(|s| store::read::iter(&dir, *s)).filter(|e| matches!(e.rec, Record::Heartbeat { .. })).count()
}

/// A window in which the watchdog must be fed at least once: a third of `WatchdogSec=30`
/// (deploy/linkwatch.service), so two late feeds still do not restart the monitor.
const FEED_WINDOW_S: u64 = 10;

/// Task 0497 f1 (arch review B): `heartbeat_s` may be 1..=60, but the watchdog was fed once per
/// `heartbeat_s`. With 40 or 60 systemd killed a healthy monitor every ~33 s. The feed now has its
/// own timer; `heartbeat_s` sets only the heartbeat records.
#[tokio::test]
async fn fs_e02_the_watchdog_is_fed_every_10_s_whatever_heartbeat_s_is() {
    const SECS: u64 = 60;
    for heartbeat_s in [1, 30, 60] {
        let (unfed, beats) = run_for(heartbeat_s, SECS, false).await;
        assert_eq!(unfed, Vec::<u64>::new(), "heartbeat_s = {heartbeat_s}: 10 s windows (start s) without a feed");
        let want = SECS / heartbeat_s;
        assert!((want..=want + 1).contains(&(beats as u64)), "heartbeat_s = {heartbeat_s}: {beats} heartbeats in {SECS} s");
    }
    // Hard case: the tick loop hangs with heartbeat_s 60: no feed at all, systemd restarts it.
    let (unfed, _) = run_for(60, SECS, true).await;
    assert_eq!(unfed.len() as u64, SECS / FEED_WINDOW_S, "a hung tick loop fed the watchdog");
}

/// Review 0497 r1 f3: after a stall longer than `heartbeat_s` (the host was suspended or the
/// runtime did not run), the loop wrote one heartbeat at once and then a second one in the same
/// instant. One is enough: the beat and the feed go on from the wake-up time, with no burst.
#[tokio::test]
async fn fs_e02_a_stall_of_the_loop_gives_one_heartbeat_and_one_feed_not_two() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = Config::default();
    cfg.intervals.heartbeat_s = 10;
    let (ctx, stop) = ctx_on(d.path(), &["lo"], cfg).await;
    ctx.last_tick_mono.store(mono_ns(), Ordering::Relaxed);
    FEEDS.with(|n| n.set(0));
    tokio::time::pause();
    let run = tokio::spawn(heartbeat_loop(ctx.clone()));
    for _ in 0..20 {
        tokio::task::yield_now().await; // the first heartbeat and feed, at the start
    }
    assert_eq!(FEEDS.with(Cell::get), 1, "the first feed");
    // One jump of 35 s: the loop was not running (no step of the clock in between).
    tokio::time::advance(Duration::from_secs(35)).await;
    for _ in 0..20 {
        // Small steps: each lets the timer driver run, as in the real loop.
        tokio::time::advance(Duration::from_millis(1)).await;
        tokio::task::yield_now().await;
    }
    let feeds = FEEDS.with(Cell::get);
    let beats = stop_and_count(ctx, &stop, run, d.path()).await;
    assert_eq!(beats, 2, "the start and one after the stall (a second one in the same instant is a burst)");
    assert_eq!(feeds, 2, "the start and one after the stall");
}

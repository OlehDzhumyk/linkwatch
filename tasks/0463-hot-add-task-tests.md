---
id: 0463
title: Tests for the hot-add task wiring (0457 review f1-f3)
status: done
priority: p2
size: s
depends: 0457
branch:
---

## Why

Review `reviews/2026-12-09-0457-claude-opus-5-5-r1.md` (round 1, verdict merge) found test gaps in the 0457 wiring. If the Wi-Fi spawn rule `|| ctx.hot_add.is_some()` (crates/lw-run/src/session_run.rs:191) or the reopen `end` closure (crates/lw-run/src/rtnl_task.rs:19, crates/lw-run/src/sentinels_task.rs:31) is wrong, CI stays green. A run that starts with no Wi-Fi path then gets no masking evidence for a hot-added Wi-Fi path. Kind: collector. Model: Sonnet.

## Done when

- [x] f1: a test fails when the Wi-Fi spawn rule for auto mode is removed (a run with no Wi-Fi path at start, then a Wi-Fi path is added, gets station and power-save records).
- [x] f2: a test fails when the rtnl or uevent listener does not reopen after the path list grows.
- [x] f3: the gap is written as a known limit at `rtnl_loop`'s `follow` in rtnl_task.rs with the reason (no test: it would pin a known defect).
- [x] f5 (nit): a listener that cannot open sends `NotSeen` once per run, not once per hot add.
- [x] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; show each new test red with the fix reverted.

## Follow-ups

- Review 0457 f3: a change of a start path in the reopen gap of the rtnl listener is lost, because
  `Listener::new` takes a new snapshot as its baseline. A fix changes lw-sense (carry the old
  baseline into the new listener); task 0463 does not touch that crate. Known limit, comment in
  `crates/lw-run/src/rtnl_task.rs` at `follow`.

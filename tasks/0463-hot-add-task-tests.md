---
id: 0463
title: Tests for the hot-add task wiring (0457 review f1-f3)
status: todo
priority: p2
size: s
depends: 0457
branch:
---

## Why

Review `reviews/2026-12-09-0457-claude-opus-5-5-r1.md` (round 1, verdict merge) found test gaps in the 0457 wiring. If the Wi-Fi spawn rule `|| ctx.hot_add.is_some()` (crates/lw-run/src/session_run.rs:191) or the reopen `end` closure (crates/lw-run/src/rtnl_task.rs:19, crates/lw-run/src/sentinels_task.rs:31) is wrong, CI stays green. A run that starts with no Wi-Fi path then gets no masking evidence for a hot-added Wi-Fi path. Kind: collector. Model: Sonnet.

## Done when

- [ ] f1: a test fails when the Wi-Fi spawn rule for auto mode is removed (a run with no Wi-Fi path at start, then a Wi-Fi path is added, gets station and power-save records).
- [ ] f2: a test fails when the rtnl or uevent listener does not reopen after the path list grows.
- [ ] f3: a link, address or route change of a start path in the reopen gap is not lost (a test row), or the gap is written as a known limit in rtnl_task.rs with the reason.
- [ ] f5 (nit): a listener that cannot open sends `NotSeen` once per run, not once per hot add.
- [ ] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; show each new test red with the fix reverted.

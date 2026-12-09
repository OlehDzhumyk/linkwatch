---
id: 0466
title: Start-check NO-GO log line is sometimes never written (0460 did not fix the flake)
status: todo
priority: p1
size: s
depends: 0460
branch:
---

## Why

After 0460 (wait on the log line with `Log::holds`, 20 s), `cli::start_check::tests::a_no_go_start_check_never_stops_the_run` still failed in the local golden check on master 2026-12-09 (after the 0152b2 merge): it waited 21 s and the line `start check: NO-GO; top action: ...` never came. The card said `done`/`no_go` (asserts before it passed), and other log lines of the same run were captured. So the cause is not timing: the line is sometimes not written or not captured (for example a thread-local log subscriber while the line is logged on another runtime thread, or a phase published before the log call on a path that skips it). Unknown cause, so Model: Opus. Kind: collector (start check).

## Done when

- [ ] The cause is found and written here (which thread logs the line, which subscriber captures it).
- [ ] If the product can skip the log line: fix the product (the NO-GO line is the user-visible record of the start check). If only the test capture misses it: fix the capture.
- [ ] The test passes 50 runs in a row under load on the CI host (show the command and result), and still fails when the log line is removed.
- [ ] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; a stress run of the test.

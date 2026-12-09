---
id: 0466
title: Start-check NO-GO log line is sometimes never written (0460 did not fix the flake)
status: done
priority: p1
size: s
depends: 0460
branch: t3/w67-0466
---

## Why

After 0460 (wait on the log line with `Log::holds`, 20 s), `cli::start_check::tests::a_no_go_start_check_never_stops_the_run` still failed in the local golden check on master 2026-12-09 (after the 0152b2 merge): it waited 21 s and the line `start check: NO-GO; top action: ...` never came. The card said `done`/`no_go` (asserts before it passed), and other log lines of the same run were captured. So the cause is not timing: the line is sometimes not written or not captured (for example a thread-local log subscriber while the line is logged on another runtime thread, or a phase published before the log call on a path that skips it). Unknown cause, so Model: Opus. Kind: collector (start check).

## Done when

- [x] The cause is found and written here (which thread logs the line, which subscriber captures it).
- [x] If the product can skip the log line: fix the product (the NO-GO line is the user-visible record of the start check). If only the test capture misses it: fix the capture.
- [x] The test passes 50 runs in a row under load on the CI host (show the command and result), and still fails when the log line is removed.
- [x] No new Verdict, cause or Attribution; golden diff empty.

## How to check

Full CI on the CI host; a stress run of the test.

## Result

Cause (proved). The lead "a thread-local capture misses a line logged on another thread" is
rejected for the NO-GO line: `journal` runs in `Runner::publish`, a `tokio::spawn` task of the
caller's runtime. In the test that is the one thread of `#[tokio::test]`, where the capture is set
(src/cli/start_check.rs:68 and :81). The `start-check` thread runs only the check.

The line is lost in tracing-core 0.1.36 (`callsite.rs:544-566`). tracing stores, per call site, if
a subscriber wants it, at the first call of the site. While the process has at most one `Dispatch`
(`has_just_one`), it asks only `get_default` of the thread of that first call (`Rebuilder::JustOne`).
`cargo test` (scripts/verify-changed.sh:133, where the miss was seen) runs all tests in one process.
When the capture of `a_no_go_start_check_never_stops_the_run` is the only `Dispatch` and a test
without a capture (`a_new_run_replaces_the_result`, the recheck test) calls `journal` first, the
NO-GO call site is stored as "never" for the whole process. The capture then gets no NO-GO line,
but gets the lines of other call sites (the reported symptom). The next `Dispatch::new` makes the
store again, so the miss is rare.

Product: not changed. The service has one global subscriber (src/main.rs:179) and no scoped one, so
`get_default` gives it on each thread and the line is always written.

Fix (test capture, src/cli/start_check/tests.rs `Log::capture`): a `NoSubscriber` `Dispatch` that
lives for the whole process. With it a capture is never the only `Dispatch`, so tracing asks all
live subscribers (`never` + the capture's `always` = `sometimes`: each event asks the subscriber of
its own thread). Captures stay thread-local: no cross-talk between two tests.

Evidence (CI host, `set -a; . "$(git rev-parse --git-common-dir)/handover/ci-host.txt"; sh "$AK_CI_REMOTE" --repo . <commit>`):
- RED d75bd5cb: new test `a_line_called_first_by_another_thread_is_captured` (24 new call sites,
  each called first on a thread without a capture) failed: "line 0 is missing", also on retry.
- GREEN fb2fa334 (fix + 50 TEMP copies of the NO-GO test): 1447 tests passed, 2 runs (default and
  `--no-default-features`). Note: CI uses nextest, one process per test, so these 50 runs do not
  share a process; the cross-test case is the RED test above.
- RED a0b6c04e (TEMP, the NO-GO journal line removed): `a_no_go_start_check_never_stops_the_run`
  failed after 21 s ("the log never got the line"), also on retry; 1395 passed, 2 failed (the
  other one is the journal test). Two earlier tries of this proof (5b256231, 15b0dfc3) stopped at
  compile errors, not at tests.
- A child-process stress in `cargo test` mode was tried (90388f1e) and dropped: clippy forbids
  `Command::new` (no subprocesses).
The tests in `src/cli/wire/tests.rs` have the same capture pattern; they gain from the witness only
when a start_check capture ran first in the process (file not owned by this task).


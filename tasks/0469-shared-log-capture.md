---
id: 0469
title: One shared test log capture with the tracing witness (0466 review f1)
status: done
priority: p2
size: s
depends: 0466
branch: t3/w70-0469
---

## Why

Review 0466 r1 f1: tracing-core 0.1.36 caches a callsite's interest from the first caller's
thread while the process has only one Dispatch. 0466 fixed it for `src/cli/start_check/tests.rs`
with a static `NoSubscriber` witness. `src/cli/wire/tests.rs:52` and
`crates/lw-run/src/tests/site_log.rs:54` (`with_default`) have the same capture code without the
witness, so a log line that a test without capture calls first can be lost (a flaky test).
r1 f2 (nit): two witnesses close the narrow first-capture race (`callsite.rs:544-566`).

## Done when

- [x] One test helper holds the capture and the witness; the three files use it (no copy).
- [x] A test that fails without the witness for wire and lw-run (as `a_line_called_first_by_another_thread_is_captured`).
- [x] No sleep or wall-clock assert.
- [x] Owned files: src/cli/start_check/tests.rs, src/cli/wire/tests.rs, crates/lw-run/src/tests/site_log.rs, a new test helper file, this file

## How to check

Full CI on the CI host; the RED test commit fails first.

## Result

- `src/cli/test_log.rs` (`#[cfg(test)]`) holds `Log` and the witnesses for the start check and the wire tests.
  `crates/lw-run/src/tests/log_capture.rs` holds the same for the lw-run lib tests (another crate, so another binary).
  `site_log.rs` loads it with `#[path]`, because its parent `tests.rs` is not an owned file.
- Two witnesses (r1 f2). A new subscriber stores `JustOne` when the process has at most one subscriber
  after it (`callsite.rs:551-557`, push first). One witness: the first capture sets `JustOne` again, and a thread
  that registers a line then asks only its own default and can cache "no" without a lock (`callsite.rs:562-566`).
  Two witnesses: the flag is off before the first capture starts, so every registration after it takes the read lock.
  A thread that read the flag before the second witness and stores late is not closed in theory; the capture's own
  start rebuilds every stored result, so it needs a stall across two rebuilds.
- Red tests: `a_line_called_first_by_another_thread_is_captured` in `src/cli/wire/tests.rs` and `crates/lw-run/src/tests/site_log.rs`.

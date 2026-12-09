---
id: 0469
title: One shared test log capture with the tracing witness (0466 review f1)
status: todo
priority: p2
size: s
depends: 0466
branch:
---

## Why

Review 0466 r1 f1: tracing-core 0.1.36 caches a callsite's interest from the first caller's
thread while the process has only one Dispatch. 0466 fixed it for `src/cli/start_check/tests.rs`
with a static `NoSubscriber` witness. `src/cli/wire/tests.rs:52` and
`crates/lw-run/src/tests/site_log.rs:54` (`with_default`) have the same capture code without the
witness, so a log line that a test without capture calls first can be lost (a flaky test).
r1 f2 (nit): two witnesses close the narrow first-capture race (`callsite.rs:544-566`).

## Done when

- [ ] One test helper holds the capture and the witness; the three files use it (no copy).
- [ ] A test that fails without the witness for wire and lw-run (as `a_line_called_first_by_another_thread_is_captured`).
- [ ] No sleep or wall-clock assert.
- [ ] Owned files: src/cli/start_check/tests.rs, src/cli/wire/tests.rs, crates/lw-run/src/tests/site_log.rs, a new test helper file, this file

## How to check

Full CI on the CI host; the RED test commit fails first.


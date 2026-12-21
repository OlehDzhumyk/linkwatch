---
id: 0546
title: Journal follow-ups from review 0542: addresses at INFO, place names, journald multi-line, real-path test
status: doing
priority: p2
size: s
depends: 0542
branch: t3/task-0546
---

## Why

Review 0542 r1 (`reviews/2026-12-20-0542-claude-opus-5-5-r1.md`) and the NOT DONE of the 0542 report. The journal still holds addresses and place names at INFO, and multi-line text loses its level.

## Done when

- [x] The ISP hop address and the gateway address in `crates/lw-sense/src/probe/mod.rs:172,190,195,204` are at DEBUG. The pairing-code prefix in `crates/lw-web/src/pairing_routes.rs:254` is at DEBUG. The panic text in `crates/lw-run/src/heavy_queue.rs` and `crates/lw-web/src/api/build_thread.rs` holds no address. Evidence: `the_ipv6_gateway_is_logged_at_debug_only` (the hop lines at 190, 195, 204 changed the same way, no test: they need a network walk), `an_approval_logs_the_start_of_the_code_at_debug_only`, `a_panic_line_holds_no_address`. `heavy_queue.rs` and `build_thread.rs` log a fixed text with no address: not edited; the cause is in the hook line, which is scrubbed.
- [x] "switching to a new session" and the session-stopped ERROR line show the session time stamp, not the point or label (`crates/lw-run/src/lib.rs:207,372`, `log/panic.rs:25`). Evidence: `the_task_stopped_line_has_the_session_time_stamp_and_no_point`; the "switching" line has no field now (no test: it needs a full session switch).
- [x] Under journald every line of a multi-line text has a level prefix, or the text is one line (`src/journal_log.rs:35`, `crates/lw-run/src/log/panic.rs:39`). Evidence: `every_line_of_a_multi_line_text_has_its_priority`.
- [x] `under_journald` compares `JOURNAL_STREAM` device and inode with `fstat` of stdout (`src/journal_log.rs:22`). Evidence: `the_variable_must_name_the_device_and_the_inode_of_stdout`.
- [x] A test builds the logger through `init_logging`, not a copy, and a fixture session through the tick path fails when the `StateChange` emit is removed (`crates/lw-run/src/log/tests.rs`). Done: the logger is built by `journal_log::logger`, which `init_logging` and the tests call (`each_level_gets_its_priority_and_no_line_has_colour_codes_or_a_time`, `the_plain_log_has_no_priority_prefix`). Moved to task 0552 (not done here): the fixture session through the tick path. `Paths::record` and `Probed` are private to `crates/lw-run/src/tick.rs`, and a test needs one `#[cfg(test)] mod` line there (file not owned by this task).
- [x] Repeat state: an interface that goes away resets its entry (`crates/lw-run/src/log/repeats.rs:21`). Evidence: `an_interface_that_goes_away_and_returns_logs_its_state_again` (30 minutes without a poll; `limits::REPEAT_IDLE`).
- [x] Owned files: `crates/lw-sense/src/probe/mod.rs`, `crates/lw-web/src/pairing_routes.rs`, `crates/lw-run/src/heavy_queue.rs`, `crates/lw-web/src/api/build_thread.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/log/**`, `src/journal_log.rs`, `src/main.rs`, `CHANGELOG.md`

## How to check

Full CI on the CI host. `--no-default-features` passes.

Round 2 (review r1): CHANGELOG states the lines that changed and the known limits; scrub fixed for `ip:addr`, `[addr]`, `core::cell`; the error text of a stopped task is scrubbed; `REPEAT_IDLE` doc corrected. Moved to 0552: f2, f4 code, f5, f7, f8, the tick-path StateChange test, the hop-line tests.

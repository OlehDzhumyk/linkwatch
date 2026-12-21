---
id: 0552
title: Session stamp and addresses out of the remaining INFO and WARN journal lines
status: done
priority: p2
size: m
depends: 0546
branch: t3/task-0552
---

## Why

Review 0546 r1 (`reviews/2026-12-21-0546-claude-opus-5-5-r1.md`): f1, f2, f4, f5, f7, f8. The session id holds the point slug, so INFO lines with the full id put a place name in the journal. A peer IP and the listen address are at INFO or WARN.

## Done when

- [x] Every INFO or WARN line that holds the session id or a session path logs `stamp(session)` instead: `crates/lw-run/src/session_run.rs:101,112`, `crates/lw-store/src/retention/bundles.rs:125`, `crates/lw-store/src/retention/mod.rs:462`, `crates/lw-session/src/evidence.rs:208`, `crates/lw-session/src/lib.rs:116`, `crates/lw-session/src/live.rs:162`.
  Evidence: `lw_store::session_id::stamp_of` at each line; tests `retention::log_tests::a_deletion_line_has_the_session_time_stamp_and_no_point`, `evidence::log_tests::an_unreadable_index_line_has_the_session_time_stamp_and_no_point`, `tests::session_log::the_session_lines_have_the_time_stamp_and_no_point` (red on 4753934b). `lw-session` `lib.rs:116`, `live.rs:162`: changed, no test.
- [x] `stamp_of(id)` lives next to the id builder in `crates/lw-run/src/session_choice.rs`; a round-trip test with a point that holds `_`. The copy in `crates/lw-run/src/log/mod.rs:17` is deleted.
  Evidence: the builder and `stamp_of` are in `crates/lw-store/src/session_id.rs` (not `session_choice.rs`: `lw-store` and `lw-session` cannot import `lw-run`); `session_choice.rs` calls `build`. Test `session_id::tests::the_stamp_of_a_built_name_is_its_time_stamp`.
- [x] The peer IP in `crates/lw-web/src/token_guard.rs:98` and the listen address in `crates/lw-web/src/lib.rs:347,349` are at DEBUG.
  Evidence: tests `a_peer_with_too_many_wrong_tokens_is_not_named_at_info_or_above`, `the_listen_address_is_not_in_a_line_at_info_or_above` (red on 4753934b).
- [x] The repeat table drops the entries of interfaces that are not in `wifi_paths` each round (`crates/lw-run/src/wifi_tasks.rs:142`); a "works again" line is not lost when the poll interval is longer than the idle limit.
  Evidence: `Repeats::keep_only` each round; no clock, `REPEAT_IDLE` deleted. Test `log::tests::a_path_that_goes_away_and_returns_logs_its_state_again` (red on 4753934b); the 86400 s case red only through the old API (report 0552).
- [x] One tracing capture helper for tests replaces the copies in `crates/lw-sense/src/probe/log_tests.rs`, `crates/lw-web/src/pairing_routes/log_tests.rs`, `crates/lw-run/src/log/tests.rs`, `crates/lw-run/src/tests/site_log.rs`. One `payload_text` function for the panic payload (`crates/lw-run/src/lib.rs:204`, `crates/lw-run/src/log/panic.rs:19`).
  Evidence: `crates/lw-run/src/log/capture.rs`, taken by `#[path]` in lw-sense, lw-web, lw-store and lw-session tests; `tests/log_capture.rs` deleted. `log::panic::payload_text`.
- [x] Owned files: `crates/lw-run/src/session_run.rs`, `crates/lw-run/src/session_choice.rs`, `crates/lw-run/src/log/**`, `crates/lw-run/src/lib.rs`, `crates/lw-run/src/wifi_tasks.rs`, `crates/lw-run/src/tests/site_log.rs`, `crates/lw-store/src/retention/bundles.rs`, `crates/lw-store/src/retention/mod.rs`, `crates/lw-session/src/evidence.rs`, `crates/lw-session/src/lib.rs`, `crates/lw-session/src/live.rs`, `crates/lw-web/src/token_guard.rs`, `crates/lw-web/src/lib.rs`, `crates/lw-web/src/pairing_routes/log_tests.rs`, `crates/lw-sense/src/probe/log_tests.rs`, `CHANGELOG.md`
- [x] Panic and error text (NOT done: `mask_text` gives `cor[hidden]ll` for `core::cell`, a row of the test; the fix belongs in the IPv6 finder of lw-model (`redact_ip.rs`), not owned; report 0552): `crates/lw-run/src/log/panic.rs` `scrub` calls `lw_model::mask_text(.., Audience::Guest)`; `is_address` and `address_span` are deleted (review 0546 r2 f10). Rows in `a_panic_line_holds_no_address`: `192.0.2.1-192.0.2.9`, `cafe:192.0.2.1`, `192.0.2.1-eth0` (f11).
      Done in 0553.
- [x] Also from 0546: the tick-path test (a fixture session fails when the `StateChange` emit is removed) needs a `#[cfg(test)] mod` line in `crates/lw-run/src/tick.rs`. Add `crates/lw-run/src/tick.rs` to the owned files when you do it.
  Evidence: `tick::state_line_tests::a_path_that_falls_and_returns_gives_one_line_each_way` passes, and fails with the emit line deleted (CI run-script).

## How to check

Full CI on the CI host. `--no-default-features` passes. No golden change.

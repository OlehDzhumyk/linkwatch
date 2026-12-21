---
id: 0581
title: "Flaky test: a manager event at .000 milliseconds has no fraction in its time"
status: review
priority: p2
size: xs
depends:
branch:
---

## Why

CI on 2026-12-21 failed once: `a_network_manager_state_change_of_wlo1_is_one_stored_event_with_its_three_codes` (`crates/lw-run/src/managers_task_tests.rs:164`). The stored time was `...T18:43:06Z`, the test expects `.000`. A rerun on the same commit passed.

## Done when

- [x] Decide which is right: the test checks the instant, not the text. The format stays (chrono writes no fraction at .000). A change of the format broke 3 tests: a compat test requires that an old line without fraction writes back unchanged, and a model test round-trips nanoseconds. All readers parse with chrono and take both forms.
- [x] A test with a zero-millisecond time passes every run.

## How to check

Full CI.

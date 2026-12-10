---
id: 0460
title: CONTRACTS line for the lw-core clap feature; the start-check NO-GO log test is flaky under load
status: done
priority: p2
size: xs
depends: 0176, 0434
branch: t3/w64-0458-0460
---

## Why

Two small items. (1) Review 0176 r1 f1: lw-core has an optional `clap` feature (derive on `pack_rules::Audience`, enabled only by lw-support-report), but docs/CONTRACTS.md:5 says lw-core "depends only on lw-model". Write the exception (optional derive crates `ts` and `clap`, no IO). (2) `src/cli/start_check.rs` test `a_no_go_start_check_never_stops_the_run` failed once in the full local run (2026-12-09, Docker, under load) at line 314: the log text lacked "start check: NO-GO..."; it passes 6/6 alone on master and on the 0434 branch. Kind: docs + test fix. Model: Sonnet.

## Done when

- [x] docs/CONTRACTS.md states the lw-core optional derive features (`ts`, `clap`) and that they do no IO.
- [x] The test waits for the log line (an event or a bounded poll of the captured log), not for a fixed number of samples; no sleep (ratchet `test-sleep`). Show 20 runs green under load (`cargo test` with the whole crate in parallel).

## How to check

Full CI on the CI host.

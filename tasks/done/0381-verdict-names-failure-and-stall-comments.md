---
id: 0381
title: "Verdict::names_failure in lw-model; true overrun and host_stall comments (moved out of 0371)"
status: done
priority: p2
size: xs
depends:
branch: t3/w10-0381
---

## Why

Arch review 10 f5, f9, f10 were boxes of 0371. 0371 went back to design (2026-12-07), so arch
review 11 asks to land them alone before v0.14.0. They do not touch the hold automaton. The kept
version is on branch `t3/w8-tick` (27fe17b): reuse it.

## Done when

- [x] f5: `Verdict::names_failure()` in lw-model; `LiveVerdict::failing`, `verdict/mod.rs:391` and the
      tests (`live_verdict.rs`, `verdict/tests/live_host_stall.rs`, `stall_tests/views.rs`) call it.
- [x] f9: the `overrun.rs` module doc names the current rules and rows (and the broken wrap at :31-33).
- [x] f10: `verdict/host_stall.rs:7-8` comment is true (or the Rust and UI texts are the same).

## How to check

`ak check fast`; full CI; no golden change.

## Follow-ups

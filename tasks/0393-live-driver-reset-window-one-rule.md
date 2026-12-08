---
id: 0393
title: The live open-run origin uses the analyzer's driver-reset window (one rule)
status: todo
priority: p2
size: s
depends: 0379
branch:
---

## Why

Review 0379 r1 f1 (should CONFIRMED): `crates/lw-run/src/tick/open_run.rs:15,18,73` has its own driver-reset
window (30 s before, 5 s after, from `state_since`); the analyzer uses `HOST_NEAR_BEFORE_S`
(`analyze/stages/windows.rs:7`) and `driver_reset_max_offset_s` (`attribution/candidates.rs:129`) from the
episode start. Live and report can disagree: (a) `gone` reset 3 s after the start with 1 s ticks -> live
observer, report network; (b) a bad->bad change more than 30 s after the reset -> live network, report reset.
Kind: behaviour fix (rule in one place). Model: Sonnet or Opus.

## Done when

- [ ] lw-core gives one pub function for the driver-reset window; analyzer and `open_run.rs` call it,
      with the run start (not `state_since`).
- [ ] Rows for inputs (a) and (b): live origin equals the report origin; red on base.
- [ ] Nits from the same review: f3 (no 5 s poll for `not_in_verdict`), f4 (absent configured adapter:
      `not_in_verdict` before `observer`, or say why not), f5 (one name for the observer device in EN/UK).

## How to check

`ak check fast`; full CI; UI check and build.

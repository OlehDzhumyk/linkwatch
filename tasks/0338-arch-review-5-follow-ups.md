---
id: 0338
title: "Architecture review 5 follow-ups: cut mark in masking, one cap helper, size tooling after ak"
status: todo
priority: p2
size: s
depends: 0335, 0336
branch:
---

## Why

Architecture review 5 (2026-12-07, range 655a97f..2c95040, score 8/10, no must). Findings f1-f4
and f6 went into tasks 0335 and 0336. These are the rest.

## Done when

- [ ] f5: `mark_cut_at_start` (`analyze/stages/context.rs`) moves to `stages/masking.rs`; one
      `Finding` cap helper (non-observer finding: at most Medium) replaces the copy in `cap_polluted`.
      Pure refactor: no golden change.
- [ ] f10: drop the `#[cfg(test)]` peak counters in `crates/lw-session/src/live.rs`
      (`LiveSession.held_peak`, `Merge.peak`) if a test can assert the result order instead.
- [ ] f7: ADR 0006 addendum (file sizes are the ak `file-lines` rule since 0327); fix
      `docs/adr/0008-deterministic-gates.md` and the `rustfmt.toml` comment.
- [ ] f8, f9 (owner-only files: give a patch in .git/handover/): function sizes as an ak rule,
      then delete `tools/size-ratchet.py` and `tools/size-baseline.json`; one test-file glob list in
      `.agent-kit.toml`. Check first that ak supports both.

## How to check

`TARGET_VOLUME=lw-target-0338 sh scripts/verify-changed.sh`, then full CI.

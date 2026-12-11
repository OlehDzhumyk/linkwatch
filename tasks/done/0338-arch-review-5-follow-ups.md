---
id: 0338
title: "Architecture review 5 follow-ups: cut mark in masking, one cap helper, size tooling after ak"
status: done
priority: p2
size: s
depends: 0335, 0336
branch: t3/task-0338-on-base
---

## Why

Architecture review 5 (2026-12-07, range 655a97f..2c95040, score 8/10, no must). Findings f1-f4
and f6 went into tasks 0335 and 0336. These are the rest.

## Done when

- [x] f5: `mark_cut_at_start` (`analyze/stages/context.rs`) moves to `stages/masking.rs`; one
      `Finding` cap helper (non-observer finding: at most Medium) replaces the copy in `cap_polluted`.
      Pure refactor: no golden change.
- [x] f10: drop the `#[cfg(test)]` peak counters in `crates/lw-session/src/live.rs`
      (`LiveSession.held_peak`, `Merge.peak`) if a test can assert the result order instead.
- [x] f7: ADR 0006 addendum (file sizes are the ak `file-lines` rule since 0327); fix
      `docs/adr/0008-deterministic-gates.md` and the `rustfmt.toml` comment.
- [x] f8, f9 (patch written, NOT yet applied; the glob lists agree but are NOT one: see Result;
      owner-only files: give a patch in .git/handover/): function sizes as an ak rule,
      then delete `tools/size-ratchet.py` and `tools/size-baseline.json`; one test-file glob list in
      `.agent-kit.toml`. Check first that ak supports both.

## Result

- f10: the counters stay. They check how much a refresh holds, not an order. A reader that holds
  every event gives the order of `by_time`, so no report assertion can fail.
- f8, f9: the patch is `.git/handover/0338-size-rule.patch`; the owner applies it. Until then
  the old script stays on this branch. One part is not possible: an ak `max_lines` rule cannot read
  `ratchet.test_files`, so the patch makes the three glob lists agree but does not make them one.
- The ak count is per file. In one file, a new long function can replace a longer one that gets
  short, and two long functions can trade lines. The old script keyed by function.

## Open after merge (owner allowed, 2026-12-07)

- The gate patch is held. The owner chooses: accept its weaker per-file count, or wait until ak
  counts per function (`.git/ak-feedback.md` wish A).
- f10: no run proves that a reader that holds every event changes no report (lw-session tests do
  not compile on the Mac). The reason comes from `by_time.rs`.
- The local golden fixtures did not run: a refactor with no verdict, analysis or session rule.

## How to check

`TARGET_VOLUME=lw-target-0338 sh scripts/verify-changed.sh`, then full CI.

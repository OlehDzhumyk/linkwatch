---
id: 0172
title: Q9: one test that the live loop, analyze and --reclassify give the same verdict
status: done
priority: p2
size: m
depends: 0163
branch:
---

## Why

Class "one rule written in several places, and the copies disagree" (task 0158 correct pass,
2026-12-02). Seen 5 times:
- task 0146: the live loop, `analyze` and `--reclassify` gave different answers for one
  session; `testdata/golden/synthetic-dual-path` had `line_problem` in `expect.json` and
  `upstream_problem` in `expect-reclassified.json`;
- task 0153 item 1: `analyze` kept one `first_isp_ok` for the session, the live loop kept the hop per run;
- task 0163 item 2: the live loop forgets the hop when discovery finds a new hop address;
  `HopKnown` and `Reclassifier` do not, and a comment says "the three agree";
- task 0154 item 3: the "beyond the router" set was written in three places (now `Verdict::is_beyond_router`);
- task 0155 item 1: `is_authorization_key` repeated the key split of `key_strength`.

Highest level: architecture, one function that every surface calls. Done for the beyond-router
set (0154) and the key split (0155); task 0163 does it for the hop rule and task 0166 for the
`Verdict` keys. What no task covers: nothing proves the three entry points agree, so the next
copy of a rule drifts unseen. This task adds that proof as a test, after 0163 (the scenarios
below fail until 0163 is done: a test for a known defect is not written).
Model: Sonnet. Kind: tests only; a failing scenario goes to a new task, not a fix here.

## Done when

- [x] Dropped by the owner 2026-12-09 (D7); the items below are not done.
- (not done) One table of scenarios, each with a recorded run list: hop answers in run 1 and is silent
      in run 2; a new hop address in one run; a configured hop that never answers; a run that
      overlaps an earlier run after a backward clock step (task 0156 item 2).
- (not done) Each scenario runs through the live tick (`Ctx`), `analyze` and `--reclassify`. The test
      asserts the same `Verdict` and the same per-episode state from all three.
- (not done) The test fails when the hop memory is moved back to a per-surface copy (show it).
- (not done) The stale comment "the three agree" is replaced by a pointer to this test.
- (not done) Full CI passes. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0172 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-core/src/analyze/**` tests, `crates/lw-run/src/tick/**` tests, `tasks/done/0172-*.md`.

## Outcome

Dropped by the owner 2026-12-09 (questionnaire D7): not done, no work. The analyzer is frozen.

---
id: 0397
title: One reset pick and one listed-run rule for live and report
status: done
priority: p3
size: s
depends: 0393
branch: t3/w21-0397
---

## Why

Review 0393 r1 (nits, CONFIRMED):
- f2: `first_reset` and `reset_of` in `crates/lw-run/src/tick/open_run.rs:72,79` copy the analyzer's reset
  selection (`analyze/stages/facts.rs:81` earliest reset of the interface, `:117` window start, `:85` offset).
  The window bound is shared since 0393; the selection is not. A later change of one copy makes live and
  report disagree again.
- f1: `src/web/ui/src/live.ts:138` copies the list rule of `now.ts:91` (`OPEN_RUN_KEY`) as
  `origin !== "not_in_verdict"`. A new `RunOrigin` that the page does not list makes it poll every 5 s.
Kind: refactor. Model: Sonnet.

## Done when

- [x] lw-core gives "the reset that counts for a run from `start`" next to `DriverReset::is_near_start`;
      the analyzer and `open_run.rs` call it. No golden change.
- [x] One UI predicate (for example `isListed(origin)` from `now.ts`, keyed on `OPEN_RUN_KEY`) used by
      `now.ts` and `live.ts`.
- [x] Arch review 14 f6: fix the comments in crates/lw-live/src/open_run.rs:1-2 and crates/lw-run/src/tick/open_run.rs:2-3 ("the web has no rule of its own").
- [x] Owned files: crates/lw-core/src/analyze/attribution/candidates.rs, crates/lw-core/src/analyze/stages/facts.rs, crates/lw-live/src/open_run.rs, crates/lw-run/src/tick/open_run.rs, src/web/ui/dist/live.js, src/web/ui/dist/now.js, src/web/ui/src/live.ts, src/web/ui/src/now.ts, src/web/ui/test/views.mjs, tasks/done/0397-one-reset-pick-and-listed-run-rule.md

## How to check

`ak check fast`; full CI; UI check and build.

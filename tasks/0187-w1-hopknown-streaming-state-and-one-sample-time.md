---
id: 0187
title: W1: HopKnown as streaming state per run; one Envelope::sample_time; web line cap agrees with the CLI (review 3)
status: todo
priority: p2
size: m
depends: 
branch:
---

## Why

Opus review 3 (quality). Spot-checked: `crates/lw-core/src/analyze/hop.rs:72-101` (`at()` scans all
spans once `sorted` is false).

1. A clock step back in a run (even 1 ms) makes `HopKnown::at` linear in the number of spans for the
   rest of the run. A 7-day session with a lossy ISP hop (about 60k spans) costs about 7e10 compares
   in `--reclassify`.
2. A step back plus a change note gives the wrong verdict for ticks before the step
   (`by_time.rs:37` with `hop.rs:72`): 500 recorded `isp_down` ticks become `wan_down`.
3. The web line cap (`LoadOpts::max_lines`, `web/api/mod.rs:46,51`) cuts old samples, so `HopKnown`
   never sees the hop answer and `isp_down` becomes `wan_down`; CLI `analyze` says `isp_down`. The
   comment at `stages/episodes.rs:70-72` ("changes nothing for live recordings") is false then.
4. Subtraction (architecture): the fallback "sample time, else envelope time" is written 5 times
   (`by_time.rs:15`, `acc.rs:127`, `engine.rs:95`, `reclassify.rs:73`, `hop.rs:62`): one
   `Envelope::sample_time()` in `lw-model`. The ordering rule is written in 5 places
   (`acc.rs:4-10`, `live.rs:45-49`, `by_time.rs:1-6`, `hop.rs:9-17`, `reclassify.rs:19-22`): keep one, in `hop.rs`.

Plan (reviewer, Subtraction 1): keep only `{run, seen_since_reset}` per run (as the live `IspHop`);
a reset counts for samples pushed after it. Delete `answers`, `sorted`, `gap_at` and the two
order tests. For item 3 pick one: gate the demotion on `meta.version`, or seed `HopKnown` from the
dropped lines (one pass). Write the choice in the task before code (Opus; relation to 0172).

## Done when

- [ ] Tests (known-bad input, fail on master): step back with a note (item 2); line cap cut (item 3); time of `at()` stays linear after a step back (item 1).
- [ ] No golden file changes, or each change has a `Golden-change:` trailer with an explanation per entry.
- [ ] One `sample_time()`; the ordering rule is written once.

## How to check

`TARGET_VOLUME=lw-target-0187 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-model/src/**` (the envelope), `src/session/**`, `src/web/api/mod.rs`, `tasks/0187-*.md`.

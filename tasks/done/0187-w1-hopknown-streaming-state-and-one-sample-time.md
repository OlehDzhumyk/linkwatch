---
id: 0187
title: W1: HopKnown as streaming state per run; one Envelope::sample_time; web line cap agrees with the CLI (review 3)
status: done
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

- [x] Tests (known-bad input, fail on master): step back with a note (item 2); line cap cut (item 3); time of `at()` stays linear after a step back (item 1).
- [x] No golden file changes, or each change has a `Golden-change:` trailer with an explanation per entry.
- [x] One `sample_time()`; the ordering rule is written once.

## How to check

`TARGET_VOLUME=lw-target-0187 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-model/src/**` (the envelope), `src/session/**`, `src/web/api/mod.rs`, `tasks/done/0187-*.md`.

## Spec (2026-12-03)

Item 3, the choice: **seed `HopKnown` from the dropped lines** (one pass, only into the hop
state), not a gate on `meta.version`.

Reason: the hop state does more than demote `isp_down`. `EpFlags::isp_known` also picks the
layer verdict of a `wan_down` episode (`internet_problem` when known, `upstream_problem` when
not; ADR 0009). A gate on `meta.version` fixes only the demotion: a web report of a cut session
still says `upstream_problem` where the CLI says `internet_problem`. The gate also adds a second,
version-dependent hop path that the live loop does not have. The seed keeps one rule; it costs
one read of the dropped sample and event lines (memory stays one flag per run).

Shape:
1. `HopKnown` keeps `{run -> seen_since_reset}`, as the live `IspHop`. A sample sets `seen` when
   the hop answered; the note `change_note` clears it. Each counts for samples pushed after it.
   `at(run)` is O(1), with or without a clock step. `answers`, `sorted`, `gap_at` go.
2. One ordering rule, in `hop.rs` (`event_first`): in one run, the write order (`mono_ns`) when
   both envelopes have it; else `Envelope::sample_time()`. `by_time` calls it; the other files
   point to it. A step back of the wall clock then cannot put a later note before earlier
   samples (item 2).
3. `Envelope::sample_time()` in `lw-model` replaces the 5 copies.
4. `session::load` with a cut: the dropped samples and events, merged by the same rule, go into
   the analyzer's hop state only (`Analyzer::seed_hop`); the kept lines follow as now.

Relation to 0172: 0172 proves that live, `analyze` and `--reclassify` give one verdict. This task
makes the recorded hop state the same shape as the live one (push order, per run), so the three
agree by construction, also after a clock step (0172 scenario 4). The seed adds a fourth entry
point, the capped web load, to the same rule; 0172 does not cover it, the test here does.

## Result

The three tests fail on master: the step back gives `wan_down` instead of `isp_down`; the cap
gives `wan_down`/`upstream_problem` instead of `isp_down`/`line_problem`; the old timing form of
the speed test took 285 s for 200k samples. No golden file changed. CHANGELOG is not in the
owned files: the owner adds the line (web report of a cut session now keeps the ISP hop).

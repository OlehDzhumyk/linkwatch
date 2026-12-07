---
id: 0337
title: "Restart gap follow-ups: web timeline gap, run start slack, docs, per-line lookup"
status: done
priority: p2
size: s
depends: 0331, 0332
branch: t3/implement-task-0337
---

## Why

Reviews of 0331 and 0332 (Opus round 1 f1, f5, f6, f7; Gemini round 2 f7). Items that did not
block the merge.

## Done when

- [x] Web event timeline (`crates/lw-web/src/api/sessions.rs`): an old session shows the stored
      `Start.gap_s` (from the last write of any stream), the report the gap from the last line
      (shorter). Show the reader gap, or label the stored value; a test fails on master.
- [x] `RUN_START_SLACK_S` (`analyze/stages/context.rs`): measure it on the committed golden
      sessions, or state the reason for its value in `limits`.
- [x] docs/INCIDENT-ATTRIBUTION.md: a per-episode row for ADR 0011 (cut mark at a monitor gap).
      `Start.gap_s` doc in `crates/lw-model/src/model.rs` says what the store writes and what the
      reader derives.
- [x] `restart_gap.rs`: measure the HashMap lookup per line on a long session; change it only if it
      costs more than 5 % of load time.
- [x] `span_starts_in` (`analyze/stages/context.rs`): decide `[from, to)` vs `(from, to)` for a
      one-tick span at exactly the gap begin; add a boundary row (nit).

## Results

- Item 1: `recent_events` calls `session::cut_start_gaps`, which runs the `RunEnds` rule of
  `lw-session` over the sample and event lines, with the same line limit, only for a `start`
  that can have a run before it, from the day before that run can have ended (review r1 f1: the
  first start of a session reads nothing). No new API field.
- Item 2: `upgrade-v0.13.0` is the only committed golden session with a named restart; the first
  tick of each path comes 0.12 s after its `start`, but the synthetic generator of that fixture
  sets this delay, so it is no measurement of a real writer. No golden session has a suspend.
  The value (5 ticks) stays an engineering estimate; the reason is at the constant (review r1 f2).
- Item 4: measured in Docker (release), synthetic session of 3 days, 2 paths, 1 s tick, 20 runs,
  522 740 sample and event lines. `load`: 0.686 s (best of 3). `RunEnds::take` over the same
  lines (the whole step, so an upper bound of the lookup): 0.0162 s (best of 5), 31 ns per line,
  2.4 % of load time. Below 5 %: no change.
- Item 5: `(from, to)`. The gap begin is the last line before the gap, so a coverage span that
  starts there is a tick before the gap, not a fine tick after it. A span that starts at `to` is
  the episode itself. Boundary row: one-tick span at exactly the gap begin; the episode is cut.

## How to check

`TARGET_VOLUME=lw-target-0337 sh scripts/verify-changed.sh`, then full CI.

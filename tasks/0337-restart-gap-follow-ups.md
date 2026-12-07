---
id: 0337
title: "Restart gap follow-ups: web timeline gap, run start slack, docs, per-line lookup"
status: in_progress
priority: p2
size: s
depends: 0331, 0332
branch: t3/implement-task-0337
---

## Why

Reviews of 0331 and 0332 (Opus round 1 f1, f5, f6, f7; Gemini round 2 f7). Items that did not
block the merge.

## Done when

- [ ] Web event timeline (`crates/lw-web/src/api/sessions.rs`): an old session shows the stored
      `Start.gap_s` (from the last write of any stream), the report the gap from the last line
      (shorter). Show the reader gap, or label the stored value; a test fails on master.
- [ ] `RUN_START_SLACK_S` (`analyze/stages/context.rs`): measure it on the committed golden
      sessions, or state the reason for its value in `limits`.
- [ ] docs/INCIDENT-ATTRIBUTION.md: a per-episode row for ADR 0011 (cut mark at a monitor gap).
      `Start.gap_s` doc in `crates/lw-model/src/model.rs` says what the store writes and what the
      reader derives.
- [ ] `restart_gap.rs`: measure the HashMap lookup per line on a long session; change it only if it
      costs more than 5 % of load time.
- [ ] `span_starts_in` (`analyze/stages/context.rs`): decide `[from, to)` vs `(from, to)` for a
      one-tick span at exactly the gap begin; add a boundary row (nit).

## How to check

`TARGET_VOLUME=lw-target-0337 sh scripts/verify-changed.sh`, then full CI.

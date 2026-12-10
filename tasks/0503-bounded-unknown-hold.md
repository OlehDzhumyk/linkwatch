---
id: 0503
title: "Classify: a mid-run unknown tick holds the state only for a bounded time"
status: done
priority: p1
size: s
depends: 0500
branch: t3/implement-task-0500
---

## Why

Review 0500 r2 (reviews/2026-12-10-0500-claude-opus-5-5-r2.md) f1 must: after round 3 a mid-run
`Unknown` tick is neutral in `Debounce::feed` with no time limit. A host fault (all probes `fd_limit`
for 1 h) during an outage keeps the live state `wan_down`, grows `down_s` and the run summary, and
keeps the open outage and its alert: host-fault time shown as network down time. Task 0500 used its
3 rounds (max-round rule), so the rest is this task, on the 0500 branch (it depends on its code).
f2 nit: an own `Unknown` tick keeps the candidate, while an own bad tick resets it.
Kind: behaviour fix. Model: Opus.

## Done when

- [x] A named limit in `classify::limits` (with a reason): a run of mid-run `Unknown` ticks longer
      than the limit moves the debounced state to `unknown` and clears the candidate. The limit is
      longer than the TCP period in ticks, so the no-ping flicker of 0500 r1 f1 does not return.
- [x] Rows: ok, U x limit -> `unknown`; wan_down, U x limit -> `unknown`, down_s stops; ok,
      U x (limit-1), ok -> no move; ok, timeout x2, U x limit, timeout -> no `wan_down` yet.
- [x] An own `Unknown` tick resets the candidate, as an own bad tick does (0316 R2-1).

## How to check

The rows fail on f6432726; `FULL=1 ak ci remote` GREEN; local Docker verify-changed (only the
known local-k diffs).

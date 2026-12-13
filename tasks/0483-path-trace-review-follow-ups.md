---
id: 0483
title: "Path trace review follow-ups (web feed hops, echo timeout, drop counter)"
status: done
priority: p2
size: s
depends: 0226
branch: t3/w97-b10
---

## Why

Open findings of reviews/2026-12-10-0226-claude-opus-5-5-r1.md (no must). Kind: fix. Model: Opus
(f2 changes spec docs/design/path-trace.md section 3).

## Decisions (coordinator, owner may revert)

- f1: the web live feed and `/api/sessions/:id/events` drop the hop addresses of `path_trace` events
  for a read-only guest; the owner view keeps them (the ISP hop is already shown to the owner).
  Spec section 9 item 5 stays as written.
- f2: a trace echo timeout of 1000 ms makes one silent hop use about 3.2 s of the 5000 ms limit.
  Use a short per-hop echo timeout (spec change, named constant in `limits` with a reason), so
  that `silent` can occur and one router that does not answer ICMP does not stop the trace.

## Done when

- [x] f1: a test row: a guest gets a `path_trace` event without hop addresses; the owner gets them.
- [x] f2: spec section 3 and the code use the short echo timeout; a test with 3 silent hops ends with
      `silent`, not `timeout` (a dead WAN; 3 silent hops then the target end `reached`, review 0326 r3 f5).
- [x] f4: `trace_dropped` is a run counter that the session records (`counters.host.trace_dropped`).
- [x] f5: a socket error writes its reason into the event (PMTU `sizes: []` names why): `pmtu.error`;
      the trace log line names the code.
- [x] f5b: the `path_trace` event gets the `error` code too. Blocked in batch 10: a new `PathTrace`
      field breaks the `PathTrace` literal in `crates/lw-web/src/guest_trace_tests.rs` (batch 9 file).
      Evidence (2026-12-13): not done (no `error` field in `PathTrace`, crates/lw-model/src/model/trace.rs:100): moved to task 0516 (C1) with r1 f1.
- [x] f6: an "unreachable" answer from the target stops the walk.
- [x] f8: the trace gap uses a monotonic clock; a step back of the wall clock does not block traces.
- [x] f7: the 4 re-exports not related to evidence leave `model/evidence.rs`.
- [x] 0326 r3 f1: `kept.rs` skips deletion rows with `day` >= the `kept_from` day, so a bundle-only pass does not change the rule word of the kept-data line (or `RetentionDeletion` gets a bundle key).
- [x] 0326 r3 f3: a bundle is also protected by its `written_at` day, not only by its onset day.
- [x] 0326 r3 f2 (coordinator decision): docs/LIMITS.md says that a `degraded` trace with RTT over 300 ms per hop ends `silent` like a dead WAN; analysis that reads traces comes after 1.0.
- [x] 0326 r3 f4 (nit): `index.json`, `read/` and head files count in the retention total, or CONTRACTS says why not.

Blocked in batch 8 (t3/w95-b8): f4 and f5 add a session field, and a new field does not compile
until `crates/lw-store/src/compat_tests.rs` sets it; f5 also needs
`crates/lw-store/src/evidence/redact_tests.rs` (`PathTrace` literal) and f4
`crates/lw-model/src/model/run_counters.rs`. Those files were outside the batch list.
- [x] 0483 r1 f1: the bundle copy of the `pmtu` event keeps the `error` field (crates/lw-store/src/evidence/redact.rs:226), and spec §5.2 (docs/design/path-trace.md) gets the `error` row. Do it with f5b.
      Evidence (2026-12-13): not done (crates/lw-store/src/evidence/redact.rs:235 drops `error`): moved to task 0516 (C1).
- [x] 0483 r1 f2 (nit): the budget row of bundles_tests.rs:211 can fail on `u2` (`budget(60)` and an `over` value).
      Evidence (2026-12-13): not done: moved to task 0516 (C1).
- [x] 0483 r1 f3 (nit): an index that does not read: say in CONTRACTS that its bundle files count as `other_bytes`, or count them as bundles.
      Evidence (2026-12-13): not done (docs/CONTRACTS.md has no `other_bytes` line): moved to task 0516 (C1).
- [x] 0483 r1 f4 (nit): a doc line on `TRACE_DROPPED`: drops of the last 10 s go into the next session.
      Evidence (2026-12-13): not done (crates/lw-run/src/trace_task.rs:14 has no 10 s sentence): moved to task 0516 (C1).
- [x] Lock the shrunk entry of tools/size-baseline.json (`tools/size-ratchet.py update`, needs the clippy JSON of a Linux build).

## How to check

`ak check fast`; full CI; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` (session rule change).

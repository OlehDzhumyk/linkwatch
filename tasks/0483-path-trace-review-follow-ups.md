---
id: 0483
title: "Path trace review follow-ups (web feed hops, echo timeout, drop counter)"
status: doing
priority: p2
size: s
depends: 0226
branch:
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
- [ ] f2: spec section 3 and the code use the short echo timeout; a test with 3 silent hops ends with
      `silent`, not `timeout`.
- [ ] f4: `trace_dropped` is a run counter that the session records.
- [ ] f5: a socket error writes its reason into the event (PMTU `sizes: []` names why).
- [ ] f6: an "unreachable" answer from the target stops the walk.
- [ ] f8: the trace gap uses a monotonic clock; a step back of the wall clock does not block traces.
- [ ] f7: the 4 re-exports not related to evidence leave `model/evidence.rs`.

## How to check

`ak check fast`; full CI; `TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh` (session rule change).

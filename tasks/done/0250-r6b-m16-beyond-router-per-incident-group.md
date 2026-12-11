---
id: 0250
title: R6b: M16 counts only outages beyond the router, per incident group (review 6, must fix)
status: done
priority: p1
size: s
depends:
branch: t3/implement-task-0250
---

## Why

Opus review 6, quality item 2 (must fix), quality nit 6, architecture should-fix and subtraction; checked by the coordinator.

1. Must fix. `masking.rs:64`: `beyond` takes `state == WanDown || onset == WanDown` for any cause; the doc
   says "for one path alone". Failing input: hop A answers 0-50 s, then a hop change to B that never
   answers; wlo1 WanDown 100-160 s, eth0 Ok; cause `wifi_problem`. Wrong output: M16 "The ISP hop was
   not known during 1 outage(s) beyond the router". Fix: WanDown counts only for `Verdict::SinglePath`.
2. M16 merges only the filtered episodes (`masking.rs:65-83`), `incidents::merge` merges all: wlo1
   WanDown [100,110) and [120,130) with the hop unknown, eth0 observer episode [105,125) gives
   1 incident and "2 outage(s)". Count M16 per `Group` of `incidents::merge`; delete
   `beyond_router_hop_unknown`'s own interval merge and `BlindInput.hop_known` (count from the
   `(Episode, EpFlags)` pairs before the unzip, pass a `usize`).
3. Put `cap_polluted` back where it was before 0208 (`engine.rs:141`): M16 does not read confidence.

Model: Opus. Kind: behaviour change.

## Done when

- [x] Rows for items 1 and 2 fail on master (output shown). The M16 count never exceeds the incident count (a row says so).
- [x] No second overlap merger in `masking.rs`; golden diff explained per entry; full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0250 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `testdata/golden/**`, `CHANGELOG.md`, `tasks/done/0250-*.md`.


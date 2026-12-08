---
id: 0402
title: Live open run reads the classifier's outage run; delete track_run
status: done
priority: p2
size: s
depends: 0397
branch: t3/w22-0402
---

## Why

Arch review 14 S1 with f2, f3, f7 (.git/handover/1-0-arch-review-14.md). `crates/lw-run/src/tick/open_run.rs:46-69` keeps a second run tracker (is_over builds a fake OutageEvidence; track_run; BadRun in lw-live IfaceLive). PathClassifier already keeps the same run per path (`classify.rs:159-163`). Defects: f2 OpenRun.since is the debounced start (`open_run.rs:123`), the report episode starts at the first bad tick (1 s ticks, debounce 3: Now says t0+2, report t0); f3 "linked" uses carrier only (`open_run.rs:59`) while classifier and analyzer use has_link(carrier, state). Kind: refactor plus behaviour fix. Model: Opus.

## Done when

- [x] The classifier exposes its outage run start and last bad tick; the live open run reads them. is_over, track_run, BadRun and IfaceLive::bad_run are deleted.
- [x] Rows: OpenRun.since equals the report episode start (f2); a Wi-Fi with an address but no carrier flag then assoc_lost opens a live run as the report does (f3). Red on base.
- [x] The 0393 live-vs-report table still passes.
- [x] Owned files: CHANGELOG.md, crates/lw-core/src/classify.rs, crates/lw-core/src/classify/evidence.rs, crates/lw-live/src/lib.rs, crates/lw-live/src/open_run.rs, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/open_run.rs, crates/lw-run/src/tick/paths.rs, tasks/0402-live-open-run-reads-classifier-run.md

## State table (before code)

1 s ticks, debounce 3, merge gap 5 s. Start: `OpenRun.since` of a new run; report: the last episode start.

| Case | Ticks | Report start | Live on base | Live after |
| --- | --- | --- | --- | --- |
| f2 wan_down from t0 | Up 10, Wan 20 | t10 | t12 (debounced) | t10 |
| run shorter than the debounce, then a real run | Up 10, Wan 2, Up 10, Wan 20 | t22 (short run closed by the gap) | t24 | t22 |
| blip inside the merge gap | Up 10, Wan 2, Up 3, Wan 20 | t10 (one episode) | t17 | t10 |
| link lost and back inside one run | Up 10, Wan 5, Gone 3, Lan 10 | t10 | t12 | t10 |
| short return inside one outage | Up 10, Wan 50, Up 4, Wan 10 | t10 | t66 (new debounced run) | t10 (same episode) |
| driver reset near the run start (0393/0397 pick) | Up 10, Gone 20, reset t10 | t10, observer | t12, observer | t10, observer |
| restart in the middle of a run | new classifier after restart | first bad tick before restart (gap <= 5 s merges) | first debounced tick after restart | first bad tick after restart: the live loop does not see older ticks |
| f3 Wi-Fi address, no carrier flag, then assoc_lost | live: carrier false gives `link_down` (`instant_state`), so `has_link` = carrier | no episode until carrier | same as report | same as report |
| 0393 live-vs-report origin table | `the_live_origin_of_a_driver_reset_is_the_origin_of_the_report` | unchanged | pass | pass |

f3: live, `has_link(carrier, inst)` equals `carrier`, because `inst` lacks link when carrier is false. The classifier's run gives the one rule; no row can be red on base live.

## How to check

`ak check fast`; full CI.

## Result

- `PathClassifier::outage_run` (`OutageEvidence::run`): the first and last bad tick of the outage,
  by the analyzer's episode rule (`has_link`, `is_no_link_tick`, merge gap). The open run starts
  there; a path without an outage run (wired, no link: no report episode) starts at its debounced
  bad state, as before.
- Deleted: `is_over`, `track_run`, `BadRun`, `IfaceLive::bad_run`, `IfaceLive::carrier_seen`. The
  reset and carrier memory are `open_run::RunMemory` in the tick loop, not in the live snapshot.
- `paths.rs`: read-only accessors `PathSet::classifier`, `Paths::classifiers` (coordinator grant).
- f3 (accepted by the coordinator): not reproducible live. Carrier false gives `link_down`
  (`instant_state`), so `has_link(carrier, inst)` equals `carrier`; no red row. The classifier's
  run now gives the one rule anyway.
- Restart in the middle of a run: the live run starts at the first bad tick after the restart; a
  report episode can merge across the restart. No test: the live loop does not see older ticks.
- Golden diff: none. API fields: none changed (`bad_run`, `carrier_seen` were `serde(skip)`).

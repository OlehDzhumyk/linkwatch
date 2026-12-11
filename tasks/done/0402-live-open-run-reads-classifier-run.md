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
- [x] Owned files: CHANGELOG.md, crates/lw-core/src/classify.rs, crates/lw-core/src/classify/evidence.rs, crates/lw-live/src/lib.rs, crates/lw-live/src/open_run.rs, crates/lw-run/src/tick.rs, crates/lw-run/src/tick/open_run.rs, crates/lw-run/src/tick/open_run/tests.rs (new: the tests of open_run.rs, size limit), crates/lw-run/src/tick/paths.rs, tasks/done/0402-live-open-run-reads-classifier-run.md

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

## Round 2 (review r1, Opus: f1-f4)

| Case | Ticks | Report | Live on ee16e53 | Live after r2 |
| --- | --- | --- | --- | --- |
| f1 wired cable out after a closed episode | Up 10, Wan 3, Up 3, cable out 10 | episode t10-t12, none after | since t10, network | since t18 (debounced start), network |
| f1 wired USB pull after a closed episode | same, adapter gone t16, reset t16 | as above | since t10, network | since t18, observer |
| f2 our speed test, then the outage goes on | Up 10, own 30, Wan 10 | episode from t10 | since t10, network | since t40, network |
| f2 our speed test inside an open run (0379) | Up 10, Wan 5, own 20, Wan 10 | episode from t10 | t10 network, t15 own_load, t35 network | same |
| f3 short return inside one outage, then Up 10 | Up 10, Wan 50, Up 4, Wan 10, Up 10 | one episode t10-t73 | open t12-t61 and t66-t75 | open t12-t78 (closes at t79 with the episode), since t10 |
| f4 debounce > merge gap, reset dropped from the event list | outage ends, debounced still bad | n/a | observer -> network | observer kept |

- f1: the open run ignores an outage run that is over at the tick (`OutageRun::is_stale`, the
  rule of `OutageEvidence::is_stale`). The fallback is the debounced start (t18), as on base. The
  first no-link tick (t16) would need a second tracker of no-link ticks, which this task deletes;
  the report has no episode there to match.
- f2 (coordinator decision): a new open run shows the first bad tick that is evidence
  (`OutageRun::first_counted`: not our own activity, not a late host). Live-vs-report difference
  on purpose: the report episode starts at its first bad tick, also when it is our own; the live
  start is after our activity. The one place: `open_run.rs` `shown_since`.
- f3 (coordinator decision): the open run stays open, with its origin, while its outage run is
  open; it ends at the tick where the report closes the episode (more than the merge gap after
  the last bad tick). A new outage run never continues an open run that the old one held.
- f4: an open run keeps its run start and reset while it stays open.
- A run shorter than the debounce has a report episode but no open run (the debounce).

## Round 3 (re-check r2, Opus: f1, f2)

- f1: Up 10, Wan 2 (counted), own test 30, Wan 10. On 98c37e3 the live run showed since t10,
  network (our 30 s test as network time). Now `OutageEvidence::add` forgets `first_counted` on a
  discounted bad tick, as the debounce forgets its candidate on our own bad tick: since t42.
  A late-host bad tick is discounted too, so it also clears it (the observer is never the
  network). `first_counted` is live only: gateway evidence, `start`, `last_bad` and the verdict
  do not change.
- f2: CHANGELOG says the live start after our own test and the live end at the episode close.

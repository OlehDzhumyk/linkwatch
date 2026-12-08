---
id: 0402
title: Live open run reads the classifier's outage run; delete track_run
status: todo
priority: p2
size: s
depends: 0397
branch: t3/w22-0402
---

## Why

Arch review 14 S1 with f2, f3, f7 (.git/handover/1-0-arch-review-14.md). `crates/lw-run/src/tick/open_run.rs:46-69` keeps a second run tracker (is_over builds a fake OutageEvidence; track_run; BadRun in lw-live IfaceLive). PathClassifier already keeps the same run per path (`classify.rs:159-163`). Defects: f2 OpenRun.since is the debounced start (`open_run.rs:123`), the report episode starts at the first bad tick (1 s ticks, debounce 3: Now says t0+2, report t0); f3 "linked" uses carrier only (`open_run.rs:59`) while classifier and analyzer use has_link(carrier, state). Kind: refactor plus behaviour fix. Model: Opus.

## Done when

- [ ] The classifier exposes its outage run start and last bad tick; the live open run reads them. is_over, track_run, BadRun and IfaceLive::bad_run are deleted.
- [ ] Rows: OpenRun.since equals the report episode start (f2); a Wi-Fi with an address but no carrier flag then assoc_lost opens a live run as the report does (f3). Red on base.
- [ ] The 0393 live-vs-report table still passes.

## How to check

`ak check fast`; full CI.

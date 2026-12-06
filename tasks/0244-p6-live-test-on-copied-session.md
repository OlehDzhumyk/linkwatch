---
id: 0244
title: P6: before the release: the release candidate on the copied 5-day lab session (coordinator, private data)
status: todo
priority: p1
size: s
depends: 0208, 0209, 0217, 0240, 0241, 0242, 0249, 0250, 0251, 0252, 0256, 0259, 0260, 0278
branch:
---

## Why

Owner, 2026-12-03: test what is ready on the new live data before any new measurement. The data is
the private copy outside the repo (path in the coordinator's notes, never in the repo). Run in
Docker, read-only, no copies or hard links: `analyze` with and without `--reclassify`, the web
report, the support pack (EN and UK, all audiences), peak memory against 256 MB. Explain every
change against the last numbers: 55 network and 69 observer incidents, 49 micro-drops.

Scenarios: (1) counts equal the last run, or each change is explained by a merged task. (2) live,
load and reclassify agree (0236). (3) the pack headline equals the web headline (0217).

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [ ] Aggregate numbers only in the report; each change explained; defects become task files with synthetic reproductions.

## How to check

`TARGET_VOLUME=lw-target-0244 scripts/ci.sh --docker`.
Files you own: `tasks/0244-*.md` and new task files only.

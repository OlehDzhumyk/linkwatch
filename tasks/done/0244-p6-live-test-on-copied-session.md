---
id: 0244
title: P6: before the release: the release candidate on the copied 5-day lab session (coordinator, private data)
status: done
priority: p1
size: s
depends: 0208, 0209, 0217, 0240, 0241, 0242, 0249, 0250, 0251, 0252, 0256, 0259, 0260, 0278
branch: t3/task-0244-rc-replay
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

- [x] Aggregate numbers only in the report; each change explained; defects become task files with synthetic reproductions.

## How to check

`TARGET_VOLUME=lw-target-0244 scripts/ci.sh --docker`.
Files you own: `tasks/done/0244-*.md` and new task files only.

## Result

Release candidate 90ba712b, release build, local Docker, session mounted read-only (2026-12-11).

- Counts equal the last numbers: 55 network, 69 observer, 0 inconclusive incidents; 49 micro-drops
  on the Wi-Fi path. v0.13.0 gives 73 / 51 / 67 on the same data; the bisection over master merges
  names merge 756f4486 (task 0191, scan tail is observer-caused) as the one change.
- Full load and `--reclassify` give the same report except Wi-Fi `degraded_ticks` (889 recorded,
  534 reclassified). Cause: the states were recorded by 0.10.0; since task 0191 the classifier
  keeps scan-tail ticks out of its loss window. v0.13.0 gives 935 on both paths, the first merge
  that splits them is 756f4486.
- The web report and all six support packs (isp, landlord, admin; EN, UK) give the same headline as
  `analyze`; web and CLI packs are equal except `generated_at`.
- Peak RSS: CLI 39 to 41 MB per command; the service after 1 report and 6 packs 143 MB, after
  24 packs 235.5 MB (plateau) - under 256 MB, but see 0508.
- Defects: 0507 (web report drops episodes after 100 without a total), 0508 (malloc arenas keep
  about 235 MB), 0509 (`down_s` -0.0 in JSON).

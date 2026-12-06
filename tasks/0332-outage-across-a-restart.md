---
id: 0332
title: "An outage across a short restart: one incident, or the part after it is marked as cut"
status: todo
priority: p2
size: s
depends: 0308
branch:
---

## Why

Review of 0308 (Opus, round 2, f10). `testdata/golden/upgrade-v0.13.0`: one outage of both paths
(10:05:00-10:05:20) has a restart of 10 s inside it. The report has two episodes per path (8 s and
2 s), so `network_incidents` is 3 and `incidents.upstream_problem` is 2 for one real outage. The
2 s part starts at the first tick of run 2, so its real start is unknown, but it has `blinded: []`
and confidence high. The network is not blamed falsely (both parts were measured as down), but the
count is too high and the start is not named as unknown.

## Done when

- [ ] Decide (Opus, ADR if it changes the verdict rules): join the episodes of one path across a
      named monitor gap, or mark the episode that starts at a run start as cut at its start.
- [ ] A table row fails on master; `upgrade-v0.13.0` expect.json changes as decided; Golden-change
      trailer with each diff entry explained. Second-family review (verdict logic).

## How to check

`TARGET_VOLUME=lw-target-1-0 sh scripts/verify-changed.sh`, then full CI.

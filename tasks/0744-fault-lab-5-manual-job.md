---
id: 0744
title: "Fault lab 5: the job that a person starts"
status: blocked
priority: p2
size: s
depends: 0740, 0741
branch:
---

## Why

A disposable virtual machine keeps the lab away from each computer of the owner. The files are protected: this task needs the owner's yes to decision 1.
Specification: [docs/design/fault-lab.md](../docs/design/fault-lab.md), sections 6 and 7, decision 1. No work before the pause ends and before the owner accepts the draft.

## Done when

- [ ] A new workflow file with only `workflow_dispatch`, `permissions: contents: read`, no secret, and a time limit. Inputs: set (smoke or full), rows, seed.
- [ ] Test: a push and a pull request do not start it. A copy of the triggers of `ci.yml` is red here.
- [ ] One build of linkwatch; the lab jobs use this file. The truth has its commit.
- [ ] Q0 for 5 min runs first in each job. If it is not clean, the job stops and gives no score.
- [ ] The output is one artifact: truth, sessions, TSV, table. A search for host names, user names and paths of the runner in it finds nothing.
- [ ] The job fails for a defect of the lab, never for a bad score.
- [ ] One line in `scripts/ci.sh` runs `test_score.py`. It adds less than 5 s and needs no root.
- [ ] The real duration of one smoke set and of the build stands in section 7 instead of the estimate.

## How to check

One smoke run, started by the owner or the coordinator. Full CI stays green.

Files you own: `.github/workflows/fault-lab.yml` (new), `scripts/ci.sh` (one line), section 7 of `docs/design/fault-lab.md`, `tasks/0744-*.md`

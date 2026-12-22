---
id: 0611
title: "CI after 0602: the new image, the target size limit, the first GitHub run"
status: done
priority: p1
size: s
depends: 0602
branch: t3/task-0611
---

## Why

Task 0602 made the full run faster and added checks. These parts need the merged branch first. The owner allowed the CI changes of 0602 on 2026-12-22; this includes the image patch. The size limit is in a file of agent-kit, outside this repository.

## Done when

- [x] The first GitHub run after the merge of 0602 is green: `portable`, `static`, `hygiene`, `test`. The target cache of the job `test` is saved (run 51038411701; cache of 2026-12-22 10:57 UTC).
- [x] The owner decided on the target size limit of the CI hosts: 16000 MB on the fast host, 12000 MB on the slow one (8000 MB before). Yes on 2026-12-22; both hosts have it. The slow host had 31 GB free before the change and 25 GB after a full run.
- [x] The image patch is on a branch of its own. The new image is built on the CI hosts, and a full run of this branch is green with 0 skipped gates before the merge.
- [x] The two `tar` copies in `scripts/ci.sh` stop the run when the copy fails (review 0602 r2, R5). `scripts/verify-changed.sh` has the form to copy.
- [x] The two stale texts of review 0602 r2 (R6) are correct.
- [x] A task exists for a check of `lw-tls`, `cve` and `alerts` on native macOS and Windows runners: 0612. 0585 and 0591 are closed or say what stays.

The release part of the .rpm is task 0582.

## How to check

The GitHub run of the merge commit; the last line of the full device run says "all checks passed", not "skipped gates".

Rejects: the merge of the image patch before a green run with the new image.

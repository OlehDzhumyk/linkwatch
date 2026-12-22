---
id: 0602
title: "CI review: a faster full run, new checks, patches for the image and the cache"
status: done
priority: p1
size: m
depends:
branch: t3/ci-review
---

## Why

The owner asked on 2026-12-22 to check whether the CI is efficient, to compare it with the CI of the other projects, and to improve it. The branch changes owner-only files (`.agent-kit.toml`, `scripts/ci.sh`, `.github/workflows/ci.yml`), so the owner approves the merge.

## Done when

- [x] A full warm run on the fast CI host takes at most 220 s (290 s before), with the same tests and no gate removed: 198 s and 200 s on the branch.
- [x] The portable check passes for macOS and Windows with and without task 0495 (review round 1, F1), and on the merge with master 888ef38c.
- [x] The `static` job deletes an old `.rpm` of a restored cache before the build (F3). The GitHub run shows the result (0611).
- [x] The owner decided on the CI changes and on the `prune.py` patch (yes, 2026-12-22).
- Moved to 0611: the image patch, the target size limit, the two `tar` copies, the first GitHub run, the task for native runners.
- Moved to 0582: the release part of the .rpm.

## How to check

The times of two full warm runs on the fast host. `scripts/check-portable.sh` for both targets. The GitHub run of the merge commit.

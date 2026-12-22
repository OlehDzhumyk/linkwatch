---
id: 0602
title: "CI review: a faster full run, new checks, patches for the image and the cache"
status: doing
priority: p1
size: m
depends:
branch: t3/ci-review
---

## Why

The owner asked on 2026-12-22 to check whether the CI is efficient, to compare it with the CI of the other projects, and to improve it. The branch changes owner-only files (`.agent-kit.toml`, `scripts/ci.sh`, `.github/workflows/ci.yml`), so the owner approves the merge.

## Done when

- [ ] A full warm run on the fast CI host takes at most 220 s (290 s before), with the same tests and no gate removed.
- [ ] The portable check passes for macOS and Windows with and without task 0495 (review round 1, F1).
- [ ] A restored cache with an old `.rpm` does not make the `static` job red (F3).
- [ ] The owner decided on the image patch with the target size limit, on the `prune.py` patch, and on the release part of 0582.
- [ ] The owner decided on the two `tar` copies in `scripts/ci.sh` (from 0274): a failed copy can still give a green run on a part of the tree. `scripts/verify-changed.sh` has the fix to copy.
- [ ] The first GitHub run after the merge is green: `portable`, `static`, `hygiene`.
- [ ] A follow-up task checks `lw-tls`, `cve` and `alerts` on native macOS and Windows runners.

## How to check

The times of two full warm runs on the fast host. `scripts/check-portable.sh` for both targets. The GitHub run of the merge commit.

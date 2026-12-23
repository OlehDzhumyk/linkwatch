---
id: 0624
title: "CI image: fixed digests of the base images, and one copy that is not checked"
status: todo
priority: p3
size: s
depends: 0611
branch:
---

## Why

Review 0611 r1, n1 and n2. `ci/Containerfile` takes its two base images by tag: the same file can give another image later. `scripts/verify-linkwatch.sh:131` copies the tree with `tar | tar`; when the first `tar` fails, the check runs on a part of the tree.

## Done when

- [ ] Both base images have a digest beside the tag. The text says how to update it.
- [ ] A failed copy stops `scripts/verify-linkwatch.sh` (form: `copy_tree` in `scripts/ci.sh`), with a red run.
- [ ] A full run is green on both CI hosts with the new image and 0 skipped gates.

## How to check

`sh scripts/verify-linkwatch.test.sh`; `FULL=1 ak ci remote` on each host.

Owner-only file: `ci/Containerfile`. The owner permitted this change on 2026-12-23, for this task only.

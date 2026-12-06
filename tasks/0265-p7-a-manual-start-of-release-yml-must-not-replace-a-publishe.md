---
id: 0265
title: P7: a manual start of release.yml must not replace a published release
status: todo
priority: p1
size: xs
depends:
branch:
---

## Why

Found by 0240, confirmed by the coordinator (read of the workflow). The publish step of `.github/workflows/release.yml` also runs on `workflow_dispatch`. From `master` it selects the tag of the `Cargo.toml` version and uploads with `--clobber`.

## Done when

- [ ] The publish step runs only for a `v*` tag ref.
- [ ] A rollback step for a bad release is written and was tried once (not on a published release).
- [ ] Owned files: .github/workflows/release.yml, CHANGELOG.md

## How to check

Full CI passes.

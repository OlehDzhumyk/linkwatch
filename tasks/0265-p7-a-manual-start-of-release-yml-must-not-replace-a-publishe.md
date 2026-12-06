---
id: 0265
title: P7: a manual start of release.yml must not replace a published release
status: done
priority: p1
size: xs
depends:
branch: t3/1-0-release-publish
---

## Why

Found by 0240, confirmed by the coordinator (read of the workflow). The publish step of `.github/workflows/release.yml` also runs on `workflow_dispatch`. From `master` it selects the tag of the `Cargo.toml` version and uploads with `--clobber`.

## Done when

- [x] The publish step runs only for a `v*` tag ref.
- [x] A rollback step for a bad release is written and was tried once (not on a published release).
  Written: `docs/ops/release.md`. Tried: the host part (dpkg downgrade keeps the config, Docker).
  The GitHub part (`gh release edit --draft`) needs a release: moved to RELEASE-1.0 R9 (owner).
- [x] Owned files: .github/workflows/release.yml, CHANGELOG.md

## Result (2026-12-06, 1.0 coordinator)

`packaging/publish-release.sh` publishes: it stops on an existing release (no `--clobber`) and
on a commit without a green CI run (the release `verify` job runs no `cargo deny`, ratchet or
size check, so a tag could publish what CI rejects). Table test with a stub `gh`:
`packaging/publish-release.test.sh` (5 rows, in CI); a mutant without the exists check fails it.

## How to check

Full CI passes.

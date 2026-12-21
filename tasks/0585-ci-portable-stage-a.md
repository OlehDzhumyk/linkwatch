---
id: 0585
title: Platform seam: CI compiles the 12 portable crates for macOS and Windows
status: todo
priority: p2
size: s
depends: 0584
branch:
---

## Why

Without a check in CI, the next Linux-only call goes into a portable crate and nobody sees it. Design: section 6 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [ ] `scripts/check-portable.sh` holds the crate list and checks one target, with default features and with all features.
- [ ] The owner applied the patch: job `portable` in `.github/workflows/ci.yml`, a step in `scripts/ci.sh`, `rustup target add` in `ci/Containerfile`.
- [ ] A temporary `lw-sense` dependency in `lw-store` makes the check fail (shown in the report, not committed).
- [ ] The report gives the time per target; the limit is 5 minutes.
- [ ] Owned files: `scripts/check-portable.sh`

## How to check

Full CI on the CI host.

Rejects: a missing target that gives a green result in CI.

Model: Sonnet. Owner-only file: **yes**: the worker writes the patch to `.git/handover/`, the owner applies it (`.github/workflows/ci.yml`, `scripts/ci.sh`, `ci/Containerfile`).

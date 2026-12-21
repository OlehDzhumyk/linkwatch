---
id: 0585
title: Platform seam: CI compiles the 13 portable crates for macOS and Windows
status: todo
priority: p2
size: s
depends: 0584
branch:
---

## Why

Without a check in CI, the next Linux-only call goes into a portable crate and nobody sees it. Design: section 6 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [ ] `scripts/check-portable.sh` holds the crate list (13 crates, `lw-clock` included) and checks one target, with default features and with all features.
- [ ] A missing target fails only when `CI_PORTABLE_REQUIRED` is set. The GitHub job and `ci/Containerfile` set it. The local `scripts/ci.sh --docker` run has no targets and prints "skipped".
- [ ] The owner applied the patch: job `portable` in `.github/workflows/ci.yml`, a step in `scripts/ci.sh`, `rustup target add` and `ENV CI_PORTABLE_REQUIRED=1` in `ci/Containerfile`.
- [ ] A temporary `lw-sense` dependency in `lw-store` makes the check fail (shown in the report, not committed).
- [ ] The report gives the time per target; the limit is 5 minutes.
- [ ] Owned files: `scripts/check-portable.sh`

Review note (0404 r2): the `portable` job needs the same `Toolchain` step as `test` and `static`.

## How to check

Full CI on the CI host.

Rejects: a missing target that gives a green result in GitHub CI or device CI, or a red result in the local Docker run.

Model: Sonnet. Owner-only file: **yes**: the worker writes the patch to `.git/handover/`, the owner applies it (`.github/workflows/ci.yml`, `scripts/ci.sh`, `ci/Containerfile`).

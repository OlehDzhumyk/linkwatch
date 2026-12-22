---
id: 0585
title: Platform seam: CI compiles the 13 portable crates for macOS and Windows
status: done
priority: p2
size: s
depends: 0584
branch: t3/task-0611
---

## Why

Without a check in CI, the next Linux-only call goes into a portable crate and nobody sees it. Design: section 6 of `docs/design/platform-seam.md`. Kind: refactor, no golden change.

## Done when

- [x] `scripts/check-portable.sh` checks one target. Changed: the whole workspace with test code in place of 13 crates, and named features in place of all features. Not covered: `lw-tls`, `cve`, `alerts` (task 0612).
- [x] In `scripts/ci.sh`, a missing target fails only when `CI_PORTABLE_REQUIRED` is set; else it is a counted skip. `ci/Containerfile` sets it (0611). Changed: the GitHub job does not need it, because it calls `check-portable.sh`, which fails without the target.
- [x] The owner allowed the changes (0602, 0611): job `portable` in `.github/workflows/ci.yml`, a step in `scripts/ci.sh`, `rustup target add` and `ENV CI_PORTABLE_REQUIRED=1` in `ci/Containerfile`.
- [x] A Linux-only call makes the check fail. `lw-sense` is portable now, so the test of 0602 was a `std::os::unix` call in `lw-store` and a `std::os::linux` call in a test: exit 101 each.
- [x] The time per target is below the limit of 5 minutes: 33 s (macOS) and 27 s (Windows) on the fast CI host, first run with the new image; at most 120 s on the slow one, cold (0602).
- [x] Owned files: `scripts/check-portable.sh`

Review note (0404 r2): the `portable` job needs the same `Toolchain` step as `test` and `static`.

## How to check

Full CI on the CI host.

Rejects: a missing target that gives a green result in GitHub CI or device CI, or a red result in the local Docker run.

Model: Sonnet. Owner-only file: **yes**: the worker writes the patch to `.git/handover/`, the owner applies it (`.github/workflows/ci.yml`, `scripts/ci.sh`, `ci/Containerfile`).

---
id: 0240
title: P2: before the release: single-feature builds, the minimal binary, musl and Debian builds work after 0213
status: doing
priority: p1
size: s
depends: 0214
branch: t3/0240-release-builds
---

## Why

Fable's self-review of 0213: the musl and Debian builds run only on GitHub and were not run after
the crate move; builds with one feature (`cve`, `alerts`, `router-audit` alone) are not checked.
Check them once (Docker locally where possible, GitHub for musl/deb after 0214) and add the
single-feature builds to CI if they are cheap.

Scenarios: (1) `cargo build --no-default-features` builds no TLS and the binary starts. (2) each
single feature builds and its 404 "not built with" stub works. (3) the static musl amd64/arm64 and
`.deb` artefacts build from the new layout.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [ ] Each build passes (log lines shown); the binary without features starts and serves `/api/live`.

## How to check

`TARGET_VOLUME=lw-target-0240 scripts/ci.sh --docker`.
Files you own: `.github/workflows/ci.yml`, `scripts/ci.sh`, `packaging/**`, `Cargo.toml` (features only), `tasks/0240-*.md`.

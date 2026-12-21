---
id: 0320
title: "Subtraction: one deb version rule, one core-tree gate script, no lacks_link wrapper"
status: dropped
priority: p2
size: xs
depends:
branch: t3/task-0320-a (gate part: t3/task-0320)
---

## Why

Architecture review of the 0300 range (2026-12-06, subtraction).

## Done when

- [x] `packaging/deb-version.sh` (the `tr '-' '~'` rule and its comment) used by build-deb.sh and
      check-deb.sh; `packaging/publish-release.test.sh` and `check-deb.sh` still pass.
- [ ] `scripts/core-tree-gate.sh` used by `.github/workflows/ci.yml` and `scripts/ci.sh`.
- [x] classify.rs:251 `lacks_link` wrapper deleted; callers use `PathState::lacks_link`.
- [x] `tools/size-baseline.json` compare.rs lowered to its real size.

## How to check

`sh packaging/publish-release.test.sh`, `sh packaging/check-deb.sh` in Docker, `sh scripts/verify-changed.sh`.

## Result (2026-12-06, 1.0 lead thread 4)

- `packaging/deb-version.sh` prints the version with `~`; it exits 1 when Cargo.toml has none.
  Checked: `0.13.0`; a copy with `1.0.0-rc.1` gives `1.0.0~rc.1`; build-deb.sh and check-deb.sh
  in `debian:bookworm-slim` give `check-deb: OK`; `publish-release.test.sh` 6 rows OK.
- `lacks_link` wrapper deleted.
- Blocked: `scripts/core-tree-gate.sh` (same commands, called by ci.sh and ci.yml; gate moved, not
  weaker; Sonnet gate review: approve) is on branch `t3/task-0320`. `ak merge` stops a changed
  ci.yml or ci.sh: only the owner may allow it (HANDOFF "Needs owner"). compare.rs baseline was already 527 (its real size).

## Dropped

Tooling that ak replaces (owner yes, 2026-12-21).

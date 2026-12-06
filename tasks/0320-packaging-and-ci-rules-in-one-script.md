---
id: 0320
title: "Subtraction: one deb version rule, one core-tree gate script, no lacks_link wrapper"
status: todo
priority: p2
size: xs
depends:
branch:
---

## Why

Architecture review of the 0300 range (2026-12-06, subtraction).

## Done when

- [ ] `packaging/deb-version.sh` (the `tr '-' '~'` rule and its comment) used by build-deb.sh and
      check-deb.sh; `packaging/publish-release.test.sh` and `check-deb.sh` still pass.
- [ ] `scripts/core-tree-gate.sh` used by `.github/workflows/ci.yml` and `scripts/ci.sh`.
- [ ] classify.rs:251 `lacks_link` wrapper deleted; callers use `PathState::lacks_link`.
- [ ] `tools/size-baseline.json` compare.rs lowered to its real size.

## How to check

`sh packaging/publish-release.test.sh`, `sh packaging/check-deb.sh` in Docker, `sh scripts/verify-changed.sh`.

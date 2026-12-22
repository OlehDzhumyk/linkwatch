---
id: 0264
title: G16: CI sees a missing feature forward that still compiles
status: doing
priority: p2
size: xs
depends:
branch: t3/task-0264
---

## Why

Found by 0240. If the root feature `router-audit` does not forward to `lw-check/router-audit`, every compile gate passes and `linkwatch check` skips the gateway admin ports. A `cargo tree -e features -i lw-check` check can see it. The build with no features also has no check without test targets.

## Done when

- [ ] owner: (CI files) With the forward removed, CI fails (show the output).
- [ ] owner: (CI files) CI also checks `-p linkwatch --no-default-features` without test targets.
- [ ] Owned files: scripts/ci.sh, .github/workflows/ci.yml, CHANGELOG.md

## How to check

Full CI passes.

## Triage (0595, 2026-12-22)

Still open on b841f044: `scripts/ci.sh:237-247` and `.github/workflows/ci.yml:128` have no such check.

---
id: 0312
title: "1.0 R3: the documents match the product (thresholds, built views, features)"
status: done
priority: p2
size: s
depends:
branch: t3/w19-0312
---

## Why

docs/RELEASE-1.0.md R3. Docs quote thresholds and views that drifted from the code.

## Done when

- [x] A script (in `tools/`, run by `scripts/ci.sh`) checks that each threshold quoted in
      `docs/INCIDENT-ATTRIBUTION.md` equals its constant in a `limits` module.
- [x] `docs/UI-DESIGN.md` is marked built or historical per section.
- [x] README and `docs/FEATURES.md` name only views and commands that exist (`linkwatch --help`).

## How to check

`scripts/ci.sh --docker`.

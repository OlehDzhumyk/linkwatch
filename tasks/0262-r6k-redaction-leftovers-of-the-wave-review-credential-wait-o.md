---
id: 0262
title: R6k: redaction leftovers of the wave review (credential wait, over-masking)
status: todo
priority: p3
size: xs
depends:
branch:
---

## Why

Wave review of 2026-12-05 (neon and Opus). Nothing leaks; the pack masks too much.
1. The wait for a credential has no end: after `Bearer` it lives through blank lines and punctuation.
2. `Authorization: Basic :a&x` stops at `&` (the glued-separator rule also applies after `Basic`).
3. `bearer "token foo" = bar` also masks `bar`.

## Done when

- [ ] A matrix row for each input fails before the fix and passes after it; no row leaks more.
- [ ] Owned files: crates/lw-support-report/src/redact/**, CHANGELOG.md, tasks/0262-*.md

## How to check

Full CI passes.

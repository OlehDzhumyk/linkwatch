---
id: 0306
title: "Docs: analysis map (what the analysis reads and what changes a verdict)"
status: done
priority: p2
size: s
depends:
branch: t3/analysis-map-docs-on-base
---

## Why

Owner, 2026-12-06: document what the analysis reads and what influences what. One map, links to the
existing docs, no copied text. Written by a Sonnet worker at base b573cb0.

## Done when

- [x] `docs/ANALYSIS-MAP.md`: pipeline, influence table with limits, masking and observer, one path vs two, DOUBT list (D1-D15).
- [x] Owned files: docs/ANALYSIS-MAP.md

## How to check

`python3 tools/check-doc-paths.py check`; every cited function exists (grep).

## Follow-ups

- DOUBT D1 (weak signal `<=` vs `<`, 4 copies; task 0293), D5 (classifier ignores overrun and own traffic), D7 (speed test 30 s vs 45 s) can change a verdict for the same data: rule on them first. D1 fixed a4eee15 (task 0293: one `is_weak_signal`, `<=`); D5 -> 0340; D7 -> 0351.

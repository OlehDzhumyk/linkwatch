---
id: 0188
title: D7: one baseline and exception core for the ratchets; one is_test_file; doc-path check without a baseline (review 3)
status: done
priority: p3
size: s
depends: 
branch: t3/task-0188-d7-tools-baseline
---

## Why

Opus review 3 (architecture), subtraction items.

1. `tools/check-doc-paths.py:120-184` and `tools/pattern-ratchet.py:315-387` copy the same
   load/compare/check/update/main and the same "until DATE" parsing: one shared module.
2. "Is a test file" is written 3 times and disagrees: `tools/size-ratchet.py:37` (substring
   `/tests/`), `tools/pattern-ratchet.py:86-88` (path parts, plus included test modules),
   `tools/check-rule-globs.py:24` (globs). One helper in `tools/`.
3. `BASELINE` constants are unused (`pattern-ratchet.py:45`, `check-doc-paths.py:38`); `main` writes the literal again.
4. `tools/doc-paths-baseline.json` has 8 misses: fix those lines in `docs/SUPPORT-REPORT-DESIGN.md`, `docs/ROADMAP.md`, `docs/UI-DESIGN.md`; delete the baseline, the `update` mode and its entry in `tools/check-trailers.py:34`. The inline exception mark stays.

Model: Sonnet. Kind: tools and docs. Behaviour of every gate stays the same on the current tree.

## Done when

- [x] Python tests of both ratchets pass; each gate gives the same result on master before and after (shown). Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0188 scripts/ci.sh --docker`.
Files you own: `tools/*.py`, `tools/*.json` (baselines named above), `docs/SUPPORT-REPORT-DESIGN.md`, `docs/ROADMAP.md`, `docs/UI-DESIGN.md`, `tasks/done/0188-*.md`.

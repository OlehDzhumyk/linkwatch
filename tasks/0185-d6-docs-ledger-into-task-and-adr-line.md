---
id: 0185
title: D6: move the context-audit ledger into task 0160; fix the W4 line in ADR 0007 (review 2)
status: dropped
priority: p3
size: xs
depends: 
branch:
---

## Why

Opus review 2026-12-02. (1) Subtraction: `docs/process/context-audit-2026-12.md` (128 lines) is a
one-off ledger already summarized in task 0160 and the CHANGELOG: move its table into the task
file `tasks/done/0160-*.md` and delete it from `docs/`; fix every path that names it. (2) CONFIRMED:
`docs/adr/0007-cargo-workspace-enforces-layers.md:25` has the W4 line inside the W3 bullet, so
"`compare` takes `SessionResult`..." reads as W4: put W4 on its own bullet. Model: Sonnet.
Kind: docs.

## Done when

- [ ] The ledger is in the task file; the old path is gone from the repo (`grep` shown). ADR 0007 reads right. Full CI passes (`tools/check-doc-paths.py` too, if 0177 has merged).

## How to check

`TARGET_VOLUME=lw-target-0185 scripts/ci.sh --docker` passes.
Files you own: `docs/process/context-audit-2026-12.md`, `tasks/done/0160-*.md`, `docs/adr/0007-*.md`, `docs/process/*.md` (path fixes only), `CHANGELOG.md`, `tasks/0185-*.md`.

## Dropped

Item 1 is done: docs/process/context-audit-2026-12.md is gone. Item 2 (ADR 0007 W4 bullet) moved to task 0516 (C1).

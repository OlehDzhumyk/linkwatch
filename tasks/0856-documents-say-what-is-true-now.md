---
id: 0856
title: "The documents say what is built, planned and missing today"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Audit of 2026-12-25; the owner said yes to its document part. The analysis concept reads these documents next. A value that is "missing" in the text but collected in the code gives a wrong concept.

## Done when

- [ ] `docs/design/collection-inventory.md` and `docs/design/platform-signals.md`: each row says collected, planned (an open task) or missing, as the code and `tasks/` are now. A collected row names the field and the file. Line numbers that are wrong are corrected or removed. V40b and V55 say "not planned". The base commit and the date are new.
- [ ] `docs/FAILURE-SCENARIOS.md`: each partial row names its open task, or "no task" (A29, A31, A32, A33, H35). New rows, with the status "partial" and task 0857: a collector reads nothing at the start, stops later, or has no right (`reader_state`); own probes and collectors that load the line or the host at the same time. F9 says that a guest sees no place names (0840). No row is "tested" without its test.
- [ ] The status line is true in: `docs/design/access-model.md`, `canary-mark-and-stats`, `evidence-levels`, `not-measured-time`, `path-trace`, `EVIDENCE-AND-CANARY.md` ("built", with the tasks), `docs/FAULT-LAB.md` (accepted), `docs/DIAGNOSTICS-METHODS.md` (history; see the inventory).
- [ ] `docs/design/feature-map.md`: F9, F15, F18, K18 are right. Section 3 holds only conflicts between tasks; the order and the number of workers are in HANDOFF.
- [ ] `docs/process/coordinator.md` rule 5: one sentence says who reviews and who takes the place without quota. The meaning does not change: neon reviews; an Opus 5.6 read-only reviewer while neon has no quota.
- [ ] `docs/design/0371-stall-hold.md` and `docs/audit/collector-analyzer-2026-12.md` move to `docs/process/history/`; each link to them is correct.
- [ ] `docs/adr/README.md`: an index, one line for each ADR (number, title, status).
- [ ] `docs/STORE.md`: a table of all files in the data folder: file, content, who deletes it, in the support pack or bundle or not. Each row is read from the code.

## How to check

`ak docpaths`, `python3 tools/check-scenarios.py`, `ak tasks check`, `ak privacy`, `sh scripts/ci.sh --host-checks`. The report names the command or the file that proves each status change.

Files you own: `docs/design/**`, `docs/FAILURE-SCENARIOS.md`, `docs/EVIDENCE-AND-CANARY.md`, `docs/FAULT-LAB.md`, `docs/DIAGNOSTICS-METHODS.md`, `docs/STORE.md`, `docs/adr/README.md`, `docs/audit/**`, `docs/process/**`, `tasks/0856-*.md`

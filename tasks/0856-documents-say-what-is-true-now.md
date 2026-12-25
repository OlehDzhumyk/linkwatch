---
id: 0856
title: "The documents say what is built, planned and missing today"
status: done
priority: p1
size: m
depends:
branch: t3/task-0856
---

## Why

Audit of 2026-12-25; the owner said yes to its document part. The analysis concept reads these documents next. A value that is "missing" in the text but collected in the code gives a wrong concept.

## Done when

- [x] `docs/design/collection-inventory.md` and `docs/design/platform-signals.md`: each row says collected, planned (an open task) or missing, as the code and `tasks/` are now. A collected row names the field and the file. Line numbers that are wrong are corrected or removed. V40b and V55 say "not planned". The base commit and the date are new.
- [x] `docs/FAILURE-SCENARIOS.md`: each partial row names its open task, or "no task" (A29, A31, A32, A33, H35). New rows, with the status "partial" and task 0857: a collector reads nothing at the start, stops later, or has no right (`reader_state`); own probes and collectors that load the line or the host at the same time. F9 says that a guest sees no place names (0840). No row is "tested" without its test.
- [x] The status line is true in: `docs/design/access-model.md`, `canary-mark-and-stats`, `evidence-levels`, `not-measured-time`, `path-trace`, `EVIDENCE-AND-CANARY.md` ("built", with the tasks), `docs/FAULT-LAB.md` (accepted), `docs/DIAGNOSTICS-METHODS.md` (history; see the inventory).
- [x] `docs/design/feature-map.md`: F9, F15, F18, K18 are right. Section 3 holds only conflicts between tasks; the order and the number of workers are in HANDOFF.
- [x] `docs/process/coordinator.md` rule 5: one sentence says who reviews and who takes the place without quota. The meaning does not change: neon reviews; an Opus 5.6 read-only reviewer while neon has no quota.
- [x] `docs/design/0371-stall-hold.md` and `docs/audit/collector-analyzer-2026-12.md` move to `docs/process/history/`; each link to them is correct.
- [x] `docs/adr/README.md`: an index, one line for each ADR (number, title, status).
- [x] `docs/STORE.md`: a table of all files in the data folder: file, content, who deletes it, in the support pack or bundle or not. Each row is read from the code.

## How to check

`ak docpaths`, `python3 tools/check-scenarios.py`, `ak tasks check`, `ak privacy`, `sh scripts/ci.sh --host-checks`. The report names the command or the file that proves each status change.

Files you own: `docs/design/**`, `docs/FAILURE-SCENARIOS.md`, `docs/EVIDENCE-AND-CANARY.md`, `docs/FAULT-LAB.md`, `docs/DIAGNOSTICS-METHODS.md`, `docs/STORE.md`, `docs/adr/README.md`, `docs/audit/**`, `docs/process/**`, `tasks/0856-*.md`

## Follow-ups

- No open task has these: a second STUN server (V55, decision D1 b allows it); the count of devices and of wrong-token replies on macOS; the access audit log, the `api` key kind and `listen_interfaces` of `access-model.md`; the removal of `CompareReport.blinds`.
- The box for scenario C13 is in 0857 on master (review round 1, f3). No analysis and no report reads `reader_state` (B16 to B18).
- `docs/design/0371-stall-hold.md` and `docs/audit/collector-analyzer-2026-12.md` are 4-line pointers to the moved files. Comments in `crates/lw-run/src/tick/` name the old path. Change these comments, then delete the pointers.
- `HANDOFF.md` sends the reader to feature-map section 3 for the waves, and `docs/ROADMAP.md` for the order of work. Section 3 now has conflicts only.
- 0694 has no `depends` on 0760.
- `docs/STORE.md` section 5: nobody deletes a session folder, `daily/`, `summary.json` and `addr_salt`, also with retention on. Task 0860 (on master) adds the age limit of `daily/`.
- `docs/README.md` does not exist, so no index links `docs/adr/README.md`.

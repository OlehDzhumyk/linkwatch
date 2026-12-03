---
id: 0213
title: A1: move the code to the target architecture in one pass (S1 typed analyzer stages, W5-W11 crates), one Fable worker
status: todo
priority: p1
size: l
depends: 
branch:
---

## Why

Owner, 2026-12-03: finish the architecture before more bug fixes, in one pass by one Fable worker.
Reviews 3-5 found defects that came from state kept twice in the analyzer. Scope: task 0124 (S1,
with items 1-3 of 0212) and tasks 0117-0123 (W5-W11). Plan: `docs/ARCHITECTURE.md` §3.0,
ADR 0007. R1 (0125) is a separate Opus review of this branch before the merge.

The worker first collects facts (current code, dependency graph, the task files above, reviews in
`HANDOFF.md`, open bug tasks 0208, 0209, 0211, 0212), then writes its own steps and Done-when
criteria in this file, then writes code.

## Done when

- [ ] The worker replaces this line with its own criteria after the fact pass.

## How to check

(Written by the worker.)
Files you own: the whole repository except `.claude/**`, `tools/**` and `HANDOFF.md`.

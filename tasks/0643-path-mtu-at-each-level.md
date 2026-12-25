---
id: 0643
title: "Path MTU: one probe at each evidence level, with an honest answer"
status: todo
priority: p1
size: m
depends: 0641
branch:
---

## Why

"Ping works but pages do not open" can be a path that loses large packets. The probe exists only at the level `deep`, and it counts a cut answer as a full one.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.4, step C1 of section 6.5.

## Done when

- [ ] One probe runs after the start and after a link change at each level, at most once in 300 s.
- [ ] `short_answers` is stored; a cut answer is not a full one.
- [ ] The trace stays at the level `deep`; `docs/design/path-trace.md` says what changed.
- [ ] No golden file changes; bindings are generated.
- [ ] The row of step C1 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; the checks of AGENTS.md "Verifying".

---
id: 0780
title: "No \"0 walls, 0 dB\" for a plan without walls"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

`Site::estimate_rf` (`crates/lw-site/src/lib.rs`) gives 0 walls and 0 dB when the plan has no walls. This is a false number today, also for a file by hand. It needs no editor. Step 3 of [docs/design/site-editor.md](../docs/design/site-editor.md), without the parts that need a decision.

## Done when

- [ ] No walls in the plan of this unit: no estimate, and the reader gets the reason. No value in dB on any surface (map, comparison, support report, CLI).
- [ ] A plan with walls and a free line between router and room still gives 0 walls (control).
- [ ] Two rooms with a common edge do not count the wall two times (test 10).

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `crates/lw-site/**`, `crates/lw-support-report/src/points.rs`, `src/web/ui/src/site.ts`, `CHANGELOG.md`, `tasks/0780-*.md`

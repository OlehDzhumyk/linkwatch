---
id: 0782
title: "Plan editor 5: doors and wall material"
status: blocked
priority: p3
size: m
depends: 0780, 0781
branch:
---

## Why

Waits for the owner: HANDOFF section 4, #19. Step 5 of [docs/design/site-editor.md](../docs/design/site-editor.md).

## Done when

- [ ] Default material "Not sure": count of walls, no dB (decision 5). A value in dB only when each wall on the line has a material.
- [ ] A door and a wall by keyboard. The export says that "Not sure" is lost.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `src/web/ui/src/plan_*.ts`, `crates/lw-site/**`, `CHANGELOG.md`, `tasks/0782-*.md`

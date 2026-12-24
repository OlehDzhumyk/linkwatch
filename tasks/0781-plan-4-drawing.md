---
id: 0781
title: "Plan editor 4: draw rooms, router and points"
status: blocked
priority: p3
size: l
depends: 0778, 0779
branch:
---

## Why

Waits for the owner: HANDOFF section 4, #19. Step 4 of [docs/design/site-editor.md](../docs/design/site-editor.md). The owner looks at the list (0778, 0779) first and then decides if the drawing is necessary.

## Done when

- [ ] The person drags, resizes and names rooms with mouse, finger and keyboard, as in sections 6 and 7 and the mockup. Undo and redo.
- [ ] Tests 8, 14 and 15. The owner approves the mockup before code.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `src/web/ui/src/plan_*.ts`, `crates/lw-site/**`, `CHANGELOG.md`, `tasks/0781-*.md`

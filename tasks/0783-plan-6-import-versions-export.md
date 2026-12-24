---
id: 0783
title: "Plan editor 6: import, earlier plans, export"
status: blocked
priority: p3
size: m
depends: 0779, 0781
branch:
---

## Why

Waits for the owner: HANDOFF section 4, #19. Step 6 of [docs/design/site-editor.md](../docs/design/site-editor.md), sections 2 and 3. Steps 7 (L shape, trace over an image) and 8 (floors) get a task only when a person asks for them.

## Done when

- [ ] Import takes the whole file or nothing, and says why. The file by hand keeps each byte.
- [ ] Go back to an earlier plan or to the file by hand in one step. Tests 6 and 7.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `crates/lw-site/**`, `crates/lw-web/src/api/**`, `src/web/ui/src/plan_*.ts`, `CHANGELOG.md`, `tasks/0783-*.md`

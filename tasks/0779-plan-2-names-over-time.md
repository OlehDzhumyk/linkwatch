---
id: 0779
title: "Plan editor 2: a room keeps its sessions after a rename or a delete"
status: blocked
priority: p3
size: m
depends: 0778
branch:
---

## Why

Waits for the owner: HANDOFF section 4, #19. Step 2 of [docs/design/site-editor.md](../docs/design/site-editor.md), section 4.

## Done when

- [ ] Rename, delete, undo of a delete and old free text behave as in the table of section 4. No stored session is rewritten.
- [ ] Tests 2 and 3 on each surface: map, session list, comparison, support report, CLI.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `crates/lw-site/**`, `crates/lw-session/**`, `crates/lw-web/**`, `crates/lw-support-report/**`, `CHANGELOG.md`, `tasks/0779-*.md`

---
id: 0778
title: "Plan editor 1: list of rooms in the browser, own file"
status: blocked
priority: p3
size: l
depends: 0777
branch:
---

## Why

Waits for the owner: HANDOFF section 4, #19. Step 1 of [docs/design/site-editor.md](../docs/design/site-editor.md): names give most of the value and need no drawing.

## Done when

- [ ] A person adds a room by name, selects it and measures. The plan is in `<data_dir>/site-plan.toml`; a file by hand is never changed.
- [ ] A saved plan never stops the start of the service: today `lw-run` ends when the configured point is not in the site file (`crates/lw-run/src/lib.rs`).
- [ ] Tests 1, 4, 5, 11 and 13 of section 10. An ADR for the second file and its order.

## How to check

Each box is a test that is red without the change. The checks of AGENTS.md "Verifying". UI: 390 px and 1440 px, both languages.

Files you own: `crates/lw-site/**`, `crates/lw-config/**`, `crates/lw-run/**`, `crates/lw-web/src/api/**`, `src/web/ui/src/rooms.ts`, `docs/adr/**`, `CHANGELOG.md`, `tasks/0778-*.md`

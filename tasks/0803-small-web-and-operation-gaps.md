---
id: 0803
title: "Small gaps of operation: old open page, reverse proxy, demo mark, way back to an older version"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23). Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
E7, F10, F11, F12.

## Done when

- [ ] An open page of an older version sees that the server is newer and asks for a reload.
- [ ] `/api/live` sends `X-Accel-Buffering: no`; INSTALL has the steps for a reverse proxy.
- [ ] The demo page says that it is a demo.
- [ ] INSTALL says what to do with an unknown key after a way back to an older version.

## How to check

Each box is a test, red without the change. The checks of AGENTS.md "Verifying".

Files you own: `crates/lw-web/**`, `src/web/ui/**`, `docs/INSTALL.md`, `docs/FAILURE-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0803-*.md`

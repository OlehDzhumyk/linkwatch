---
id: 0796
title: "Windows: `check`, folders, rights of the token file, `web open`"
status: blocked
priority: p3
size: l
depends: 0681
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I9 (split from 0409). It waits for 0681 and a Windows computer.

## Done when

- [ ] `check` gives GO, GO WITH CAVEATS or NO GO with texts for Windows.
- [ ] The token file is closed for other accounts BEFORE any Windows package exists. Today nothing closes it (`crates/lw-config/src/credentials.rs`).
- [ ] The service runs as `NT SERVICE\linkwatch` if WT1 proves that it is enough.

## How to check

The checks of AGENTS.md "Verifying". An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `crates/lw-check/**`, `crates/lw-config/**`, `src/cli/web_open.rs`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0796-*.md`

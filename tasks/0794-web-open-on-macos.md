---
id: 0794
title: "`web open` on macOS"
status: todo
priority: p3
size: s
depends: 0793
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I5.

## Done when

- [ ] The command proves which program holds the port before it gives a code. When it cannot, it refuses.
- [ ] The code is in no list of processes.

## How to check

The checks of AGENTS.md "Verifying". An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `src/cli/web_open.rs`, `crates/lw-sense/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0794-*.md`

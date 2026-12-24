---
id: 0792
title: "The page shows the version, its date and a link to the releases"
status: todo
priority: p3
size: s
depends: 0766
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I3. Accepted by the owner, 2026-12-23. Starts after the pause. UI work is last.

## Done when

- [ ] Version and date on the page; after 180 days "This version is old". linkwatch itself makes no request.
- [ ] A guest sees no version (it helps an attacker), or the report says why it is safe.

## How to check

The checks of AGENTS.md "Verifying". An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `crates/lw-web/**`, `src/web/ui/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0792-*.md`

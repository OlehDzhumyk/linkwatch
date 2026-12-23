---
id: 0793
title: "macOS: folders, account and rights of the token file"
status: todo
priority: p3
size: m
depends: 0678, 0757
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I4 and section 4.1.

## Done when

- [ ] The places of section 4.1. The service does not run as root, or the report says what makes root necessary.
- [ ] The token file is readable by the service and an administrator only; a test proves it.
- [ ] linkwatch refuses to start when the rights are too open.

## How to check

Full CI. An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `crates/lw-config/**`, `crates/lw-store/**`, `packaging/macos/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0793-*.md`

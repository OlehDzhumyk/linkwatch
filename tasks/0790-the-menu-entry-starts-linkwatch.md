---
id: 0790
title: "Linux: the menu entry starts the measurement and opens the page signed in"
status: todo
priority: p2
size: m
depends: 0758
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I1. Accepted by the owner, 2026-12-23.
Today the entry opens a page that asks for a token, and the person needs a terminal to get it.

## Done when

- [ ] A window says what linkwatch sends and how much, then asks for the password. The service starts and the page opens signed in. Cancel starts nothing.
- [ ] The token or code is in no list of processes, no log and no browser history.
- [ ] A second account without rights gets a clear text and no data (section 10). A server without a desktop has no change.
- [ ] From 0853: the built program runs one time with a service file and one time with a closed one (`verify-linkwatch`).

## How to check

Full CI. An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `packaging/**`, `src/cli/web_open.rs`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0790-*.md`

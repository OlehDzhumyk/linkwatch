---
id: 0798
title: "Raspberry Pi: first start without screen and keyboard"
status: blocked
priority: p3
size: m
depends: 0430, 0601
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I14, section 6.3. Accepted by the owner, 2026-12-23. Blocked: it needs the hardware. It needs a real Raspberry Pi.

## Done when

- [ ] The rules of section 6.3: read the password file one time, write the token file, delete the text file; a refused password gives the reason in a new file, without the password.
- [ ] An empty file: linkwatch measures, and the page shows no data. No internet at the first start: section 6.6.
- [ ] The password is in no log and no output.

## How to check

Full CI. An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `packaging/pi-image/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0798-*.md`

---
id: 0795
title: "macOS: sign and notarize the package"
status: blocked
priority: p3
size: s
depends: 0410
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I8, section 5. The owner decided on 2026-12-23: pay Apple only when 0410 works. Blocked until the account exists. It needs the paid Apple account (99 USD per year, read 2026-12-23).

## Done when

- [ ] The release publishes a signed and notarized `.pkg`. It opens on a Mac without developer tools and without a warning.
- [ ] The key is only where section 5 permits it, never in the repository or a log. The owner puts it there.

## How to check

Full CI. An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `.github/workflows/release.yml`, `packaging/macos/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0795-*.md`

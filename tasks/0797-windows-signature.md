---
id: 0797
title: "Windows: sign the installer"
status: blocked
priority: p3
size: s
depends: 0411
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I11, section 5. The owner decided on 2026-12-23: later than Apple. Blocked until the certificate exists. It needs a paid certificate.

## Done when

- [ ] The release publishes a signed `.msi`. The report says what SmartScreen and Smart App Control show.

## How to check

Full CI. An installation test in CI where the design says so (section 9). A person at a real computer for the clicks.

Files you own: `.github/workflows/release.yml`, `packaging/windows/**`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0797-*.md`

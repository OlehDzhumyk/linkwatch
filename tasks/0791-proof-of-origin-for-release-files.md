---
id: 0791
title: "Release: a proof of origin for each file"
status: blocked
priority: p2
size: s
depends: 0765
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I2. Changes `.github/workflows`: waits for the owner, HANDOFF section 4, #16.
Today the files have only `SHA256SUMS.txt`.

## Done when

- [ ] Each release file has an attestation. INSTALL says in one command how to check it.
- [ ] A failed attestation stops the publication.

## How to check

A dry run of the release on a branch; then the check command on a file of it.

Files you own: `.github/workflows/release.yml`, `docs/INSTALL.md`, `CHANGELOG.md`, `tasks/0791-*.md`

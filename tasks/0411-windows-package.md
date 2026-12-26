---
id: 0411
title: After 1.0: Windows installer (MSI) without a signature, for testers
status: todo
priority: p3
size: m
depends: 0796
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I10. Signing is 0797.
Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. MSI or winget package that installs the service; code signing (owner decision, cost).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the owner line of 2026-12-08 is no longer in HANDOFF. Ask the owner again before the first step. The owned files come from the brief.

## Done when

- [ ] An `.msi` with service, account, firewall choice and removal. The download page does not offer it to a person before 0797.
- [ ] CI installs it, sees one measured tick, updates it and removes it; the sessions stay.

## How to check

The checks of AGENTS.md "Verifying"; for 0407-0411 also a run on the real platform.


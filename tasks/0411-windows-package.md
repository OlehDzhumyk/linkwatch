---
id: 0411
title: After 1.0: Windows installer (MSI or winget) and code signing
status: blocked
priority: p3
size: m
depends: 0408
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. MSI or winget package that installs the service; code signing (owner decision, cost).

## Done when

- [ ] Owner yes for the signing certificate.
- [ ] Release publishes the installer.
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.


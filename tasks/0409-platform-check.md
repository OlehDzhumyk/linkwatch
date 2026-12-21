---
id: 0409
title: After 1.0: linkwatch check on macOS and Windows
status: blocked
priority: p3
size: m
depends: 0407, 0408
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. `linkwatch check` items per platform: permissions, interfaces, clock, power save, firewall (macOS ALF/PF, Windows Firewall).

## Done when

- [ ] `check` gives GO, GO WITH CAVEATS or NO GO on macOS and Windows with platform fix texts.
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.


---
id: 0409
title: After 1.0: linkwatch check on macOS
status: todo
priority: p3
size: m
depends: 0679
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I6. Windows is 0796.
Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. `linkwatch check` items per platform: permissions, interfaces, clock, power save, firewall (macOS ALF/PF, Windows Firewall).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the owner line of 2026-12-08 is no longer in HANDOFF. Ask the owner again before the first step. The owned files come from the brief.

## Done when

- [ ] `check` gives GO, GO WITH CAVEATS or NO GO on macOS with platform fix texts.

## How to check

The checks of AGENTS.md "Verifying"; for 0407-0411 also a run on the real platform.


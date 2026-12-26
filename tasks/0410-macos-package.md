---
id: 0410
title: After 1.0: macOS package without a signature, for testers
status: todo
priority: p3
size: m
depends: 0409, 0793, 0794
branch:
---

## Why

Design: [docs/design/installation.md](../docs/design/installation.md), step I7. Signing is 0795.
Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. A .pkg with a launchd plist; signing and notarization need an Apple Developer account (owner decision, cost).

Correction, 2026-12-26 (backlog check; it wins over the text of this file): the owner line of 2026-12-08 is no longer in HANDOFF. Ask the owner again before the first step. The owned files come from the brief.

## Done when

- [ ] A `.pkg` with the launchd file, the text about the traffic and a removal program. The download page does not offer it to a person before 0795.
- [ ] CI installs it, sees one measured tick, updates it and removes it; the sessions stay.

## How to check

The checks of AGENTS.md "Verifying"; for 0407-0411 also a run on the real platform.


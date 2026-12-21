---
id: 0410
title: After 1.0: macOS package, signing and notarization
status: blocked
priority: p3
size: m
depends: 0407
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. A .pkg with a launchd plist; signing and notarization need an Apple Developer account (owner decision, cost).

## Done when

- [ ] Owner yes for the Apple Developer account.
- [ ] Release publishes a notarized .pkg.
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.


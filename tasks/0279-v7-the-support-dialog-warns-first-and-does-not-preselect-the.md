---
id: 0279
title: V7: the support dialog warns first and does not preselect the provider on a Wi-Fi or observer verdict
status: blocked
priority: p1
size: s
depends: 0268
branch:
---

## Why

Item 2 of task 0268 (UI critic, task 0267). It is a UI change, so the owner must approve a mockup
first (coordinator brief template). The Rust pack already sets `readiness.suggested_audience`.
Blocked until the owner approves the mockup in `docs/design/`.

## Done when

- [ ] The owner approved the mockup.
- [ ] With a Wi-Fi or observer verdict the dialog warns first and does not preselect the provider.
- [ ] Owned files: src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only. Full CI passes. Compare screenshots with the mockup.

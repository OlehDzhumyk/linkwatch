---
id: 0279
title: V7: the support dialog warns first and does not preselect the provider on a Wi-Fi or observer verdict
status: doing
priority: p1
size: s
depends: 0268
branch: t3/w8-ui
---

## Why

Item 2 of task 0268 (UI critic, task 0267). It is a UI change, so the owner must approve a mockup
first (coordinator brief template). The Rust pack already sets `readiness.suggested_audience`.
Owner, 2026-12-06 (night run): UI changes need no approval. Keep a mockup and screenshots.

## Done when

- [ ] A mockup in `docs/design/` and screenshots that match it.
- [ ] With a Wi-Fi or observer verdict the dialog warns first and does not preselect the provider.
- [ ] Owned files: src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only. Full CI passes. Compare screenshots with the mockup.

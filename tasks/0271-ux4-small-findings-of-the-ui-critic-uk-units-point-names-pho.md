---
id: 0271
title: UX4: small findings of the UI critic (UK units, point names, phone text, token page, map colours, switch point)
status: todo
priority: p3
size: m
depends:
branch:
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. UK mixes `ms` and English words, decimal point, two terms for session, doubled tooltip prefix.
2. Raw point id where a name is expected.
3. Phone says "Point at the timeline"; axes without units.
4. The no-token page is a bare English string.
5. Map status colours look like quality.
6. "Switch point" preselects the current point.
7. The header pill repeats the headline.

## Done when

- [ ] Each item is fixed, or the task says why it stays.
- [ ] Owned files: src/web/ui/**, crates/lw-web/src/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

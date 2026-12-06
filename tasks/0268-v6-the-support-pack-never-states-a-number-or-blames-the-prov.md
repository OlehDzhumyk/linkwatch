---
id: 0268
title: V6: the support pack never states a number or blames the provider without evidence
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. (blocker) A row with no data prints `0.00 % (Poor)` in the ticket text; `best_point_status` in `lw-support-report` takes a row with no data as 0.0 (cause read from the code by the critic).
2. With a Wi-Fi verdict the pack still preselects the provider audience and shows no warning that the fault is probably at home.

## Done when

- [ ] A row with no measured time prints "no data" and gets no status; a test fails on the old code.
- [ ] With a Wi-Fi or observer verdict the dialog warns first and does not preselect the provider.
- [ ] Owned files: crates/lw-support-report/src/**, src/web/ui/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

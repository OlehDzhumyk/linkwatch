---
id: 0270
title: UX3: a person without network knowledge sees one problem and the next step
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. The action is hidden in Diagnostics and is vague.
2. A DNS warning competes with the Wi-Fi headline and nothing says whose it is.
3. The first screen uses jargon (interface names, RTT, dBm).

## Done when

- [ ] Write a short spec of the first screen and get the owner's yes before code.
- [ ] Owned files: src/web/ui/**, crates/lw-core/src/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

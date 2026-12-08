---
id: 0270
title: UX3: a person without network knowledge sees one problem and the next step
status: doing
priority: p2
size: m
depends:
branch: t3/w28-0270
---

## Why

UI/UX critic, task 0267 (2026-12-06, synthetic demo only).
1. The action is hidden in Diagnostics and is vague.
2. A DNS warning competes with the Wi-Fi headline and nothing says whose it is.
3. The first screen uses jargon (interface names, RTT, dBm).

## Done when

- [ ] Write a short spec of the first screen and get the owner's yes before code.
- [ ] (design 0417 section 3.0) The spec shows the canary question (where, when, how long) and the canary health mark of 0435 next to the answer; "canary not healthy" blames no network.
- [ ] Owned files: src/web/ui/**, crates/lw-core/src/**, CHANGELOG.md

## How to check

Synthetic data only (demo or a test). Full CI passes.

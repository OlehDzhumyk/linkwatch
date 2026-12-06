---
id: 0294
title: "single_load and single_clean advise to add a cable to an Ethernet-only session"
status: todo
priority: p2
size: xs
depends: 0283
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), architecture should-fix 8, CONFIRMED. `verdict/single.rs` texts say "connect Ethernet" for a session whose only path is Ethernet. Same defect as 0249 fixed for `single_health`. Model: Sonnet.

## Done when

- [ ] A test with one `eth0` path: no advice to add a cable (fails on Base).
- [ ] EN and natural UK text; ts-rs, `dist` if needed; CHANGELOG.
- [ ] Owned files: crates/lw-core/src/verdict/**, crates/lw-support-report/src/**, src/web/ui/src/**, src/web/ui/dist/**, testdata/golden/**, CHANGELOG.md, tasks/0294-*.md

## How to check

`TARGET_VOLUME=lw-target-0294 sh scripts/verify-changed.sh`, then full CI.

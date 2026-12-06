---
id: 0298
title: "A Wi-Fi outage outside the cable session time is blamed on Wi-Fi"
status: todo
priority: p1
size: s
depends: 0283
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), quality should-fix 4, PLAUSIBLE. `lw-support-report` `wifi_path_incidents` counts each network-caused Wi-Fi episode, also when no cable session ran then, and also `WanDown`/`IspDown`/`Dns` states that the gateway shows are beyond the radio. Result: `wifi_only_fault` and "do not file an ISP ticket". Check after 0283: the behaviour may differ. Model: Opus.

## Done when

- [ ] A test with the review scenario fails on Base.
- [ ] Only episodes that overlap cable coverage and are not beyond the radio count as Wi-Fi-only.
- [ ] Golden diffs explained; CHANGELOG.
- [ ] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/0298-*.md

## How to check

`TARGET_VOLUME=lw-target-0298 sh scripts/verify-changed.sh`, then full CI.

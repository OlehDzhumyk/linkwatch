---
id: 0298
title: "A Wi-Fi outage outside the cable session time is blamed on Wi-Fi"
status: done
priority: p1
size: s
depends: 0300
branch: t3/w7-pack
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), quality should-fix 4, PLAUSIBLE. `lw-support-report` `wifi_path_incidents` counts each network-caused Wi-Fi episode, also when no cable session ran then, and also `WanDown`/`IspDown`/`Dns` states that the gateway shows are beyond the radio. Result: `wifi_only_fault` and "do not file an ISP ticket". Check after 0283: the behaviour may differ. Model: Opus.

## Done when

- [x] A test with the review scenario fails on Base. (`lw-support-report` `tests::wifi_only`: both
      scenarios failed at the RED commit on the CI host; the defect stayed after task 0300.)
- [x] Only episodes that overlap cable coverage and are not beyond the radio count as Wi-Fi-only.
      (`lw-core` `pack_rules::wifi_only_episodes`, table in `pack_rules/tests/episodes.rs`; Opus r1 f1:
      the gaps of a cable session are not cable coverage.)
- [x] Golden diffs explained; CHANGELOG. (No golden diff: the count needs a comparison of two
      sessions; every golden pack has one session.)
- [x] Owned files: crates/lw-core/src/**, crates/lw-support-report/src/**, testdata/golden/**, CHANGELOG.md, tasks/done/0298-*.md

## How to check

`TARGET_VOLUME=lw-target-0298 sh scripts/verify-changed.sh`, then full CI.

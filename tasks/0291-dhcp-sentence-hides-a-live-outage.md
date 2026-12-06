---
id: 0291
title: "An old DHCP server change replaces the headline of a live outage"
status: todo
priority: p1
size: s
depends: 0283
branch:
---

## Why

Opus review 7 (2026-12-06, range 640fa34..551be19), quality should-fix 1, CONFIRMED by reading. `verdict/mod.rs` `explain_with` + `verdict/evidence.rs` `before_layer` do not read `c.live`. A DHCP server change at hour 1 replaces the live hero text of a line outage at hour 50.

Owner decision stays: the DHCP headline overrides a line outage only when the DHCP server changed. This task limits the live view only. Model: Opus.

## Done when

- [ ] A test: an old DHCP event plus a live `IspDown` gives the layer sentence in the live view (fails on Base).
- [ ] The DHCP evidence is still visible as a finding.
- [ ] Each golden diff entry is explained; CHANGELOG.
- [ ] Owned files: crates/lw-core/src/verdict/**, crates/lw-web/src/**, testdata/golden/**, CHANGELOG.md, tasks/0291-*.md

## How to check

`TARGET_VOLUME=lw-target-0291 sh scripts/verify-changed.sh`, then full CI.

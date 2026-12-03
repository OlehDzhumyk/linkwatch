---
id: 0209
title: V3: the one-path headline gives the advice by interface role and the longest network outage (review 5, must fix)
status: todo
priority: p1
size: s
depends: 0124
branch:
---

## Why

Opus review 5, spot-checked at `crates/lw-core/src/verdict/single.rs:31`.

1. `cable` is any interface with `ticks == 0 && !had_link`: a Wi-Fi that never associated gets
   "connect the cable". Use the role; Ethernet gets the cable advice, Wi-Fi its own. One
   `IfaceReport::never_had_link()` for this and `analyze/detect.rs:137`.
2. `longest_s` and the availability leave out only observer episodes. Failing input: one path, one
   network-caused 3 s episode and one 900 s inconclusive one: the headline says "longest outage 900 s
   (1 incident(s))". Take `longest` from network-caused episodes; compute availability the same way or
   name it "all causes" and add the inconclusive count (ADR 0002).
3. `single.rs:12` doc says "the interface with the most probes"; the code takes the only measured one.

Model: Opus. Kind: behaviour change; EN and natural UK strings (web, pack).

## Done when

- [ ] Rows for items 1 and 2 fail on master. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0209 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-model/src/**`, `crates/lw-web/src/**`, `crates/lw-support-report/src/i18n/headline.rs`, `testdata/golden/**`, `docs/**`, `CHANGELOG.md`, `tasks/0209-*.md`.

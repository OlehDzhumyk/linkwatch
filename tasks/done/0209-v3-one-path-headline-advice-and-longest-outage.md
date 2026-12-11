---
id: 0209
title: V3: the one-path headline gives the advice by interface role and the longest network outage (review 5, must fix)
status: done
priority: p1
size: s
depends: 0124
branch: t3/task-0209-implementation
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

- [x] Rows for items 1 and 2 fail on master. Golden diff explained per entry.

## How to check

`TARGET_VOLUME=lw-target-0209 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/**`, `crates/lw-model/src/**`, `crates/lw-web/src/**`, `crates/lw-support-report/src/i18n/headline.rs`, `testdata/golden/**`, `docs/**`, `CHANGELOG.md`, `tasks/done/0209-*.md`.

## Result

- Item 2: `longest` comes from network-caused episodes; the availability stays the `f_iface`
  figure of the path, named "all causes but the measuring host" with the inconclusive count
  (one number for the path on every surface; ADR 0002 shows inconclusive incidents as such).
- Also: the M16 text counts the outages without a known ISP hop (follow-up of 0208).
- Not done: `support_report::build_pack` still tests `ticks == 0 && !had_link` itself (a 480-line
  baseline function; not touched).

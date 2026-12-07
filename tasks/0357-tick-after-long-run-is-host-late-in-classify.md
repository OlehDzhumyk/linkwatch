---
id: 0357
title: "The tick after a long probe run is host-late in the classifier too (loss window, DNS memory, evidence)"
status: todo
priority: p1
size: s
depends: 0340
branch:
---

## Why

Gemini r1 f4 of 0340 (must; not done in 0340: it needs a `Classify` field in lw-model).
`OverrunHold` and `analyze::ingest` treat the tick right after a long probe run as host-late
(`host_late`), but `PathClassifier` reads only `s.overrun`. `Classify::resolve(probe_ms)` does not
keep `probe_ms`. Two freezes whose next ticks fail DNS make `DnsMemory` fail for the next healthy
on-time ticks: live `Verdict::Dns` without the stall mark (urgent on Light), offline a network
`DnsDown` episode. Partial-loss ticks after a long run do the same for `Degraded`.

## Done when

- [ ] `Classify` keeps the tick length; `PathClassifier` treats the tick after a long run like an
      overrun tick in the loss window, `DnsMemory` and `OutageEvidence`; live, full load and
      `--reclassify` pass the same value.
- [ ] Rows: two freezes with failed DNS on the next tick give no `DnsDown` on healthy ticks; the
      same for partial loss and `degraded`. Each fails on the old code.
- [ ] A4 agreement test green; no golden change, or each entry explained.
- [ ] Second-family review (observer rule).

## How to check

`TARGET_VOLUME=lw-target-0357 sh scripts/verify-changed.sh`, then full CI.

## Follow-ups


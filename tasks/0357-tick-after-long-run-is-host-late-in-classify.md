---
id: 0357
title: "The tick after a long probe run is host-late in the classifier too (loss window, DNS memory, evidence)"
status: done
priority: p1
size: s
depends: 0340
branch: t3/task-0357-on-base
---

## Why

Gemini r1 f4 of 0340 (must; not done in 0340: it needs a `Classify` field in lw-model).
`OverrunHold` and `analyze::ingest` treat the tick right after a long probe run as host-late
(`host_late`), but `PathClassifier` reads only `s.overrun`. `Classify::resolve(probe_ms)` does not
keep `probe_ms`. Two freezes whose next ticks fail DNS make `DnsMemory` fail for the next healthy
on-time ticks: live `Verdict::Dns` without the stall mark (urgent on Light), offline a network
`DnsDown` episode. Partial-loss ticks after a long run do the same for `Degraded`.

## Done when

- [x] Arch review 8 f4-f6: split `crates/lw-core/src/analyze/ingest.rs` (487 of 500 lines) before adding code; `late_time` and `sample` share `prev_bad` through one function, not call order; one "own or late" predicate for `overrun.rs:162` and `ingest.rs:180`.

- [x] `Classify` keeps the tick length; `PathClassifier` treats the tick after a long run like an
      overrun tick in the loss window, `DnsMemory` and `OutageEvidence`; live, full load and
      `--reclassify` pass the same value.
- [x] Rows: two freezes with failed DNS on the next tick give no `DnsDown` on healthy ticks; the
      same for partial loss and `degraded`. Each fails on the old code.
- [x] A4 agreement test green; no golden change, or each entry explained.
- [x] Second-family review (observer rule): neon r1 approve 2026-12-07.
- [x] Arch review 7 f1-f3, S2: one predicate in `classify` (for example `discounted(own, overrun_or_late)`) replaces the 4 inline copies (classify.rs, episodes.rs x2, dns.rs); `EvidenceTick::own` and `own_named_state` get names that cover late ticks; `BadTick::sample_overrun` is deleted once the classifier has the one late rule.
- [x] Arch review 7 f8: `Ingested::sample` (analyze/ingest.rs) is at the 80-line limit: extract the episode part first.

## How to check

`TARGET_VOLUME=lw-target-0357 sh scripts/verify-changed.sh`, then full CI.

## Follow-ups


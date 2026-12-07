---
id: 0350
title: "Overrun candidate explains the wall time of a long tick, not one tick per late tick"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Follow-up of task 0304 (Gemini review, case 1C, pre-existing). The `Overrun` candidate explains
`own.overrun * tick_s` (`crates/lw-core/src/analyze/attribution/candidates.rs:62`): one tick for
each late tick. A long tick (a 2.8 s host freeze at a 1 s tick) is one late tick but blinds about
three ticks. A 2-tick episode with a 2.8 s freeze is then `HostAndNetwork`: part of a host fault is
blamed on the network. Observer rule.

## Done when

- [ ] The candidate explains the measured wall time of the late ticks (from the tick timing the
      analyzer already has), capped by a named limit with a reason.
- [ ] A row: 2-tick episode with one 2.8 s late tick at a 1 s tick gives observer, not
      `HostAndNetwork`; it fails on master. A control row: a short late tick explains one tick.
- [ ] Golden diff: each entry explained, if any (golden-diff-explainer).
- [ ] Second-family review (observer rule).

## How to check

`TARGET_VOLUME=lw-target-0350 sh scripts/verify-changed.sh`, then full CI.

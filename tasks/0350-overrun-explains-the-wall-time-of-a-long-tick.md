---
id: 0350
title: "Overrun candidate explains the wall time of a long tick, not one tick per late tick"
status: doing
priority: p1
size: s
depends:
branch: t3/implement-task-0350
---

## Why

Follow-up of task 0304 (Gemini review, case 1C, pre-existing). The `Overrun` candidate explains
`own.overrun * tick_s` (`crates/lw-core/src/analyze/attribution/candidates.rs:62`): one tick for
each late tick. A long tick (a 2.8 s host freeze at a 1 s tick) is one late tick but blinds about
three ticks. A 2-tick episode with a 2.8 s freeze is then `HostAndNetwork`: part of a host fault is
blamed on the network. Observer rule.

## Done when

- [x] The candidate explains the measured wall time of the late ticks (from the tick timing the
      analyzer already has), capped by a named limit with a reason.
- [x] A row: 2-tick episode with one 2.8 s late tick at a 1 s tick gives observer, not
      `HostAndNetwork`; it fails on master. A control row: a short late tick explains one tick.
- [x] Golden diff: each entry explained, if any (golden-diff-explainer).
- [ ] Second-family review (observer rule). Open: the coordinator runs it; status stays `doing`
      until it is done.

## Cases

Proposed rule: each late bad tick (`overrun`, or the tick after a long tick) explains the gap from
the previous tick of the same run to it, at least one tick, at most the cap
(`OVERRUN_TICK_MAX_S` 10 s or `OVERRUN_TICK_MAX_TICKS` 3.5 ticks, the larger; the same bound as
`analyze::limits::MAX_SAMPLE_INTERVAL_*`). A gap is counted at the tick that ends it, so once.

| Case | Gap | Overrun explains | Why |
|---|---|---|---|
| Late tick is the first of its run (start, restart) or has no tick time | none | 1 tick | no previous tick in the run |
| 1.6 s late tick at a 1 s tick | 1.6 s | 1.6 s (about one tick) | a real outage with short late ticks keeps the network blame |
| 2-tick episode, one late tick after a 2.8 s freeze, 1 s tick | 2.8 s | 2.8 s, clamped to the 2 s outage | host freeze, observer; master gives `host_and_network` |
| Late tick after a 120 s gap | 120 s | 10 s (cap) | a gap this long is a suspend, a clock step or lost records, not one tick |
| Gap with a suspend or a forward clock step | any | capped as above | `Suspend` (whole outage) / `ClockJump` own it; a step back gives no gap: 1 tick |
| 5 s tick, 7 s late tick | 7 s | 7 s (cap 17.5 s) | the cap scales with the tick |
| Long tick N (gap 1 s), then after-long tick N+1 (gap 2.8 s), both bad | 1 s, 2.8 s | 1 s + 2.8 s | the 2.8 s run of N is counted at N+1 only, not also at N |

## How to check

`TARGET_VOLUME=lw-target-0350 sh scripts/verify-changed.sh`, then full CI.

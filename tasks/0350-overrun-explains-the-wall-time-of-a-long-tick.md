---
id: 0350
title: "Overrun candidate explains the wall time of a long tick, not one tick per late tick"
status: done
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
- [x] Second-family review (observer rule): gemini-4-neon r1-r3 (r3 owner exception), approve on 13dc511
      until it is done.

## Cases

Rule: each late bad tick (`overrun`, or the tick after a long tick) explains the monotonic gap
(`Envelope::mono_ns`) from the line before it in the same run, at least one tick, at most
`OVERRUN_TICK_MAX_TICKS` (3.5 ticks, an alias of `analyze::limits::MAX_SAMPLE_INTERVAL_TICKS`;
owner decision 2026-12-07, review f2: a freeze blinds about 3 ticks, and the bad ticks on time
after it are real network evidence). A tick sends its line when its probes end, so each
second counts at one line only. A step of the wall clock does not move the gap (review f1).

| Case | Gap | Overrun explains | Why |
|---|---|---|---|
| Late tick is the first line of its run (start, restart) or its line has no monotonic time | none | 1 tick | no previous line in the run |
| 1.6 s late tick at a 1 s tick | 1.6 s | 1.6 s (about one tick) | a real outage with short late ticks keeps the network blame |
| 2-tick episode, one late tick after a 2.8 s freeze, 1 s tick | 2.8 s | 2.8 s, clamped to the 2 s outage | host freeze, observer; master gives `host_and_network` |
| Late tick after a 120 s gap | 120 s | 3.5 s (cap) | a gap this long is lost records or more than one stall, not one tick |
| Gap with a suspend | monotonic part | capped as above | `Suspend` owns the outage; `CLOCK_MONOTONIC` does not count a suspend |
| Forward or backward step of the wall clock | monotonic gap only | the real stall, if any | `ClockJump` owns the step; a +30 s step makes no stall time (review f1) |
| 5 s tick, 7 s, 15 s, 25 s late tick | 7 s; 15 s; 25 s | 7 s; 15 s; 17.5 s (cap) | the cap scales with the tick |
| 1 s tick, 8 s freeze, then 1 late and 9 on-time bad ticks | 8 s | 3.5 s (cap) | `host_and_network`: the on-time bad ticks are network evidence (review f2) |
| Long tick N (probes run 2.25 s), then after-long tick N+1, both bad | 3.25 s, 0.55 s | 3.25 s + 0.55 s = 3.8 s | the two gaps cover the wall span: N+1 has no one-tick floor (review r2 f1) |
| Long tick N good, then after-long tick N+1 bad (a 1-tick failure) | 0.02 s | 1 tick | the floor stays: one bad tick right after a freeze is the host's |
| Line without a monotonic time (`mono_ns` 0) | none | 1 tick | lines made by a test or a tool |

## How to check

`TARGET_VOLUME=lw-target-0350 sh scripts/verify-changed.sh`, then full CI.

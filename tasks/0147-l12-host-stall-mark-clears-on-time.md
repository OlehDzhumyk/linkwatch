---
id: 0147
title: L12: the host-stall mark stays on a real outage after the host recovers (review of f7b6fa5..90983be)
status: done
priority: p1
size: xs
depends: 
branch:
---

## Why

`run/tick/overrun.rs::OverrunHold::verdict` sets `stalled = past_hold || (v == held && stalled)`.
The mark stays for the whole verdict, also on ticks that are on time. Failing input: the host is
late for 6 ticks in a row (`MAX_HELD_OVERRUN_TICKS` = 5) when a router outage starts, so
`RouterProblem` starts on a late tick past the hold. From the next tick the host is on time, and
the outage goes on for 10 minutes on on-time ticks. At `min_outage_s` the alert says "measuring
host stalled, not confirmed as a network fault" with `urgent: false`. A real outage, confirmed by
many on-time ticks, is sent as a host stall.

The test `an_outage_seen_after_the_hold_alerts_as_a_host_stall` asserts this ("it started on a
stalled host, the mark stays"): it pins the defect.

Files: `src/run/tick/overrun.rs` only.

## Done when

- [x] An on-time tick that gives the same bad verdict clears the mark (or: the mark clears after
      a named number of on-time ticks in a row, a constant in `classify::limits` with its
      reason).
- [x] The test asserts the new rule: the alert sent after on-time ticks is the urgent network
      outage; the alert sent while every tick is still late is the host stall.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. No golden file changes.

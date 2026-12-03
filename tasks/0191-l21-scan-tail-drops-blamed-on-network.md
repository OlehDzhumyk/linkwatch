---
id: 0191
title: L21: drops 1-3 s after a Wi-Fi scan are blamed on the network
status: doing
priority: p1
size: m
depends: 
branch: t3/wifi-scan-drop-observer-hold
---

## Why

Live-data test of master (cd54699) on a 5-day, two-path session (Wi-Fi up, cable never had
link). The monitor sets `scan_active` for about 6 ticks around each scan (a scan every 900 s). A
drop that starts right after the last `scan_active` tick has no flag, so it is attributed to the
network (`network (low)`). Numbers for the Wi-Fi path of that session (6 calendar days):

- Days 1-3: no drop near a scan (0 of 24 drop runs).
- Days 4-6: 101 drop runs. 51 start inside `scan_active` (observer, correct). 18 of the other 50
  start 1.0 s to 2.9 s after the last `scan_active` tick and have no flag.
- By chance a drop run falls in that 3 s window about 0.2 times (50 runs x 3 s / 900 s).
  18 is about 100 times more. All 18 are 1 s micro-drops. They are 25 % of the 73 reported network
  incidents, they feed `micro_drops`, the availability and the headline count.

The cause is the radio coming back from the off-channel scan. The classifier already ignores
drops while `scan_active` (`classify.rs`, `PathClassifier::feed`) and the analyzer marks them
observer-caused (`engine.rs`, `own_load`), but nothing covers the ticks after the scan. The
overrun case has a hold (task 0178); the scan has none.

Failing input (synthetic, no private data): one Wi-Fi path, 1 s ticks, `scan_active = true` for
ticks 100-105, one tick with `PathState::WanDown` (gateway and internet probes fail) at tick 107,
all other ticks `Ok`. Expected: the drop is observer-caused, `network_incidents = 0`,
`observer_incidents = 1`. Today: `network_incidents = 1`, `observer_incidents = 0`. Control: the
same drop at tick 130 stays a network incident.

Model: Opus. Kind: behaviour change (a golden diff is possible: explain each entry).

## Done when

- [ ] A named constant in `analyze/limits.rs` gives the hold after the last scan tick, with the reason (measured: 3 s covers 18 of 18; check the value against the lab data shape, not by guess).
- [ ] The failing input above passes; the control at tick 130 stays a network incident. Both are table rows in an existing test table.
- [ ] Live loop and `--reclassify` agree (the classifier debounce and the analyzer use the same hold, or the doc says why not).
- [ ] The test fails on the old code (shown). Golden diff explained per entry. `--no-default-features` passes.

## How to check

`TARGET_VOLUME=lw-target-0191 scripts/ci.sh --docker` passes. Optional, by the owner: `analyze`
on the real session then gives about 55 network incidents (73 - 18) and 69 observer incidents.

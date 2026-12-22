---
id: 0615
title: The router samples of the analysis do not grow without a limit
status: done
priority: p2
size: m
depends: 0238
branch: t3/task-0615
---

## Why

Task 0238 gave the RTT lists a limit. `router_samples` is now the largest list that grows: about 2 MB for each day with a poll of 15 s (calculated, not measured). A session without retention has no memory limit because of it.

## Who reads the router polls (base 981b5de9)

Only two functions of `crates/lw-core/src/analyze/stages/telemetry.rs` read the kept list; both need
it in time order.

| Reader | Fields | What it needs |
|---|---|---|
| `router_events` (stage `facts`: reboot or WAN down near an episode) | `uptime_s`; `wan_status`, `phy_status` (`wan_down()`) | time of each reboot; is a WAN-down poll in a window of at least 60 s |
| `router_report` (report, findings, headline) | `uptime_s`; `wan_status`, `phy_status` | number of reboots and of WAN-down polls |
| `router_report` | `model`, `link_down_mbps` | the latest known value |
| `router_report` | `bytes_saturated` | was it ever true |
| `router_report` | `wan_rx_mbps`, `wan_rx_pps`, `wan_tx_pps` | median and 95th percentile |

No stage reads `source`, `wan_access`, `last_error`, `link_up_mbps` or `wan_tx_mbps`.

## Done when

- [x] The analysis keeps only the fields that its stages read, or a bounded form of them.
      `crates/lw-core/src/analyze/router_acc.rs`; `the_bounded_state_gives_the_result_of_all_polls` compares it with the rules over all polls.
- [x] No golden file changes, or each change is explained.
      No file in `testdata/golden/` changed; the golden tests pass in the full CI.
- [x] A test fails when the list keeps whole records again.
      `the_router_state_of_sixty_days_is_not_larger_than_that_of_a_week`; on the base: 345 600 entries for 60 days, 40 320 for 7 days.

## Measured

60-day test (coordinator, 2026-12-22), whole session: 40 248 kB for 30 days, 82 992 kB for 60 days.
The step of 30 days costs 42 744 kB; before this task it was 65 644 kB. The memory still grows by
about 1.4 MB for each day (Wi-Fi readings and one value per minute). `MAX_GROWTH_30_DAYS_KB` is now
55 000, so whole router records fail the test.

## How to check

The 60-day memory test of task 0238 with router records; full CI.

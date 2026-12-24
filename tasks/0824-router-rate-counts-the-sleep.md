---
id: 0824
title: "The router rate counts the time that the host slept"
status: done
priority: p2
size: s
depends: 0667
branch: t3/task-0824
---

## Why

Found by the worker of 0667, by reading. The time between two polls of the router counters comes from `Instant` (`crates/lw-router/src/lib.rs`). On Linux this clock stops while the host sleeps. After a sleep the time is too short, so the stored rate is too high. The stored value is wrong, so no later reader can repair it without the raw totals.

## Done when

- [x] A red test first: two polls with a sleep between them. If the test is green on the base, write why here and close the task.
- [x] The rate uses the real time between the two polls, or it is absent after a sleep. It is never too high.
- [x] The report names each other rate that is stored and uses a clock that stops in a sleep (link counters, host counters): repaired in the same way, or why it is correct.
- [x] Review 0667, f15: the packet totals that can decide the mark `counter_reset` are stored too, or they no longer decide it.
- [x] macOS and Windows: the report says what their clock does in a sleep.
- [x] No golden file changes.

## How to check

The tests, each red without the change; full CI on the CI host. No sleep test on the owner's Mac.

Files you own: `crates/lw-router/src/**`, `crates/lw-sense/src/**`, `crates/lw-run/src/counters_task.rs`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0824-*.md`

## Result

- The rate uses `lw_clock::boot_ns` (it counts the sleep, and no clock step moves it). It is absent when more than 300 s are between the polls, when the host slept in one of the two polls, and when a total went back over a sleep.
- `counter_reset` uses the same clock, from the start of the poll before to the end of this one. The wall clock is no longer in the rule.
- The packet totals are stored: `wan_rx_pkts`, `wan_tx_pkts`. A guest and the evidence bundle do not get them.
- Left as it was: a 32-bit total that the router cleared while the host was awake still reads as an overflow, so that one rate can be too high (`docs/LIMITS.md`). A correction changes the rates of a host that does not sleep.
- For task 0678 (macOS): `boot_ns` is `mono_ns` there. When `mono_ns` changes to `CLOCK_UPTIME_RAW`, `boot_ns` must keep a clock that runs in a sleep.
- Other rates and time differences: the counters of the host stand still in a sleep, so their time (`secs`, `mono_ns`) is correct. No other stored rate divides a counter of another device by a clock that stops.
- `Instant` in a sleep: it stops on Linux (`CLOCK_MONOTONIC`) and on macOS (`CLOCK_UPTIME_RAW`), and it goes on on Windows (`QueryPerformanceCounter`). On Windows the program does not see a short sleep in a poll, or a reset over a sleep.

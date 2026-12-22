---
id: 0641
title: "Kernel time stamps of our echo probes: collect the delay of this host"
status: done
priority: p1
size: m
depends: 0639
branch: t3/task-0641
---

## Why

A slow host makes the network look slow. The kernel can say how long our own program waited.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.2, step A1 of section 6.5.

## Done when

- [x] `host_ms` of each echo probe is stored as section 6.2 says; no stamp gives no field, never 0.
- [x] The option socket stays open for the whole run; no `SO_TIMESTAMP` and no `SO_TIMESTAMPNS`.
- [x] The probe result does not change when a stamp is missing or impossible.
- [x] The load is measured on the CI host (system calls and CPU time per hour) and is in the report.
- [x] No golden file changes; bindings are generated.
- [x] The row of step A1 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.

## State table

The two stamps and the three reads of "our clock" are all `CLOCK_REALTIME`: the kernel stamps with `ktime_get_real`, we
read `SystemTime::now()`. Each part is a difference of two values of this one clock. The RTT stays a difference of
two `Instant` values (`CLOCK_MONOTONIC`). The two clocks meet only as durations.

- `start`, `sent`, `read`: our clock before the send call, after it, and after the reply is read.
- Part 1 = `TX_SCHED` stamp - `start`. Part 6 = `read` - `RX_SOFTWARE` stamp. `host_ms` = part 1 + part 6.
- In each row `ok`, `rtt_ms` and `err` are those of the same probe without the option.

| # | State | `host_ms` | Rule |
|---|---|---|---|
| 1 | both stamps, in order | part 1 + part 6, steps of 0.01 ms | |
| 2 | no send stamp | absent | a part is unknown |
| 3 | no reply stamp (also: the first probe after the start, the kernel turns the stamps on later) | absent | a part is unknown; never `SO_TIMESTAMP(NS)` |
| 4 | no stamp | absent | a part is unknown |
| 5 | wall clock steps back between the stamp and the read | absent | part 6 is negative, or the check of row 7 |
| 6 | wall clock steps forward, the sum is above the RTT | absent | sum above the RTT |
| 7 | wall clock steps, the sum is still between 0 and the RTT | absent | `read - start` differs from the RTT by more than 1 ms |
| 8 | the reply comes before we read the send stamp | as row 1 | the kernel queues the send stamp in the send call; we read the queue after the reply |
| 9 | send stamp after the end of the send call: the packet waited for the ARP or NDP answer of the router | absent | that wait is the network, not this host |
| 10 | an ICMP error and a send stamp in one queue | as row 1 | only an entry with the origin "time stamp", type `SCHED` and packet 0 counts; the others are passed over |
| 11 | an ICMP error ends the probe | absent, the error as before | the read waits for `READABLE` and `ERROR`, as before; the stamp queue is read only after a reply |
| 12 | IPv6 | as IPv4 | the same code; the queue entry has the IPv6 type |
| 13 | the kernel refuses the option | absent | the probe continues without the option |
| 14 | two paths in the same second, a repeated sequence number | each its own | one socket per echo, so one stamp queue per echo |
| 15 | the probe times out | absent | its socket closes, and its late stamp goes with it |
| 16 | more than one device layer (VLAN, bridge) gives more than one send stamp | as row 1, the first one | the first layer is the queue of the interface that we use |

`MultiResult.host_ms`: median(RTT) - median(RTT - host part) of the answered probes. Absent when one answered probe has
no value, or when no probe answered.

## Not proved

A real ping socket: the CI container refuses it (`ping_group_range` is `0 0`, error `permission`). The tests use UDP
sockets on the loopback interface with the same option and the same code. The ignored test
`real_ping_has_a_host_part` (`probe/icmp.rs`) is the proof on a host that allows ping sockets.

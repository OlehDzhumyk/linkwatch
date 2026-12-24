---
id: 0642
title: "TCP_INFO of our own TCP probe and speed test: collect"
status: done
priority: p1
size: s
depends: 0641
branch: t3/task-0642
---

## Why

The kernel knows the handshake time without our program and the packets that came out of order.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.3, step B1 of section 6.5.

## Done when

- [x] The TCP probe stores `host_ms`, the speed test stores `SpeedTcp`, as section 6.3 says.
- [x] A short answer of the kernel (104 bytes) or a kernel below 5.4 gives no field and does not stop the program.
- [x] No field for retransmissions of a download: the kernel cannot see them.
- [x] No golden file changes; bindings are generated.
- [x] The row of step B1 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.

## State table

| # | State | Result |
|---|---|---|
| 1 | Linux 5.4 or newer, 232 bytes or more | the fields |
| 2 | kernel below 5.4 | no field; the kernel is not asked |
| 3 | new release text, short answer (a sandbox) | no field. The first look, on a socket of its own, meets the length check of `nix` and catches it. |
| 4 | the call fails, a refused connection, no body of a download | no field; the probe or speed result is as before |
| 5 | the kernel sent the SYN again (`tcpi_total_retrans` above 0) | no `host_ms`: the wait for the lost SYN is the network, not this host |
| 6 | `tcpi_rtt` 0, `tcpi_rcv_rtt` 0, `tcpi_min_rtt` at its largest number | not measured: no `host_ms`, no `rcv_rtt_ms`, no `tcp` |
| 7 | `tcpi_rtt` above the connect time | by less than 0.01 ms (rounding): `host_ms` 0. By more: no `host_ms`. |
| 8 | one of several TCP targets refuses | no `MultiResult.host_ms` (rule of 0641) |
| 9 | the kernel release cannot be read now, or no socket is free | no field now; the next probe asks again |

## Not proved

A kernel that gives 104 bytes was not run. Test: 104 bytes in the parser, and a call for 4096 bytes on a real
socket, whose answer is too short in the same way. The load was not measured: one system call per answered TCP probe
and per download.

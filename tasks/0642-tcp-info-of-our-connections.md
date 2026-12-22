---
id: 0642
title: "TCP_INFO of our own TCP probe and speed test: collect"
status: todo
priority: p2
size: s
depends: 0641
branch:
---

## Why

The kernel knows the handshake time without our program and the packets that came out of order.
The owner accepted this source on 2026-12-22 (task 0639). Specification: `docs/design/measurer-quality.md`, section 6.3, step B1 of section 6.5.

## Done when

- [ ] The TCP probe stores `host_ms`, the speed test stores `SpeedTcp`, as section 6.3 says.
- [ ] A short answer of the kernel (104 bytes) or a kernel below 5.4 gives no field and does not stop the program.
- [ ] No field for retransmissions of a download: the kernel cannot see them.
- [ ] No golden file changes; bindings are generated.
- [ ] The row of step B1 in section 6.5 is a test, red without the change.

## How to check

The tests of the step; full CI.

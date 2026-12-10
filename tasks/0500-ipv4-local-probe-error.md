---
id: 0500
title: "IPv4 tick: a probe with a local error (fd_limit) is not measured, not loss"
status: blocked
priority: p1
size: s
depends: 0496, 0499
branch: t3/implement-task-0500
---

## Why

Task 0499 maps EMFILE/ENFILE to the probe code `fd_limit`, and IPv6 already treats local errors as
not measured (ADR 0012 rule 7). The IPv4 tick (`probed` in crates/lw-run/src/tick.rs) counts every
failed probe as loss and drops the code for the internet and TCP probes. So an fd leak still shows
as a network outage on IPv4: an observer fault blamed on the network. Kind: behaviour fix. Model: Opus.

## Done when

- [ ] In the IPv4 tick, a probe result with a local error code is dropped from the loss count (not measured), as in IPv6.
- [x] One line in ADR 0012 extends rule 7 to IPv4.
- [x] Test: an internet probe with `fd_limit` on every target gives no loss for that tick; a real timeout still gives loss.

## How to check

The test fails on master; `FULL=1 ak ci remote` GREEN; local Docker verify-changed (tick state changes).

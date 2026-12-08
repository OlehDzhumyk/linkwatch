---
id: 0421
title: rtnetlink event listener: link, address, route, neighbour events with ms time
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory N5, gap G6.
Link, address and route state is read once per tick from sysfs. A carrier loss shorter than 1 s,
a DHCP address loss, a default-route change, or a gateway neighbour `FAILED` state has no exact
time. rtnetlink multicast groups (`RTNLGRP_LINK`, `IPV4_IFADDR`, `IPV4_ROUTE`, `NEIGH`, and the
IPv6 groups) give these as events without any permission. Model: Sonnet. Kind: collector.

## Done when

- [ ] `crates/lw-sense/src/rtnl_events.rs` (new) reads the groups with an explicit timeout and a bounded queue; it never blocks the tick.
- [ ] Events stored with ms time: link up and down, address add and remove, default route change, gateway neighbour state; addresses as roles (`self`, `gateway`), MAC hashed per session.
- [ ] The events reach the evidence bundle (0427) and the event list; no new `Verdict` or cause name.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/rtnl_events.rs, crates/lw-sense/src/lib.rs, crates/lw-run/src/**, crates/lw-model/src/**, testdata/compat/**, CHANGELOG.md, tasks/0421-*.md

## How to check

Full CI on the CI host; `--no-default-features` passes.

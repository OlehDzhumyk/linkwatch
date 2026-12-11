---
id: 0421
title: rtnetlink event listener: link, address, route, neighbour events with ms time
status: done
priority: p1
size: m
depends: 
branch: t3/w27-0421
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), inventory N5, gap G6, evidence level `basic`. Owner 2026-12-08: in 1.0.
Link, address and route state is read once per tick from sysfs. A carrier loss shorter than 1 s,
a DHCP address loss, a default-route change or a gateway neighbour `FAILED` state has no exact
time. rtnetlink multicast groups give these as events without a permission.
Model: Sonnet. Kind: collector. Runs in wave A.

## Done when

- [x] `crates/lw-sense/src/rtnl_events.rs` reads `RTNLGRP_LINK`, `IPV4_IFADDR`, `IPV4_ROUTE`, `NEIGH` (and the IPv6 groups) with an explicit timeout and a bounded queue on a blocking thread; it never blocks the tick.
- [x] Events stored with ms time: link up and down, address add and remove, default route change, gateway neighbour state; addresses as roles (`self`, `gateway`), MAC hashed per session.
- [x] The events reach the event list; the evidence bundle (0427) reads them later.
- [x] Test that fails on master: a fake rtnetlink byte stream with a 300 ms carrier loss on a monitored interface gives a link-down and a link-up event 300 ms apart.
- [x] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [x] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [x] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [x] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-sense/src/rtnl_events.rs, crates/lw-run/src/rtnl_task.rs, crates/lw-model/src/model/rtnl_event.rs, tasks/done/0421-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host; `--no-default-features` passes.

## Result

Events are `EventKind::Rtnl` (`crates/lw-model/src/model/rtnl_event.rs`). The state table is the
module documentation of `crates/lw-sense/src/rtnl_events.rs`. The coordinator also granted, append
only: `crates/lw-store/src/compat_tests.rs`, one spawn line in `crates/lw-run/src/session_run.rs`
and `testdata/compat/api-fields.txt`.

The listener thread ends on the stop request and also when the run is dropped without one. A thread
that waits only for the request stops the runtime from shutting down.

Cost, measured on the CI host with a release test build (a temporary probe, not committed):

- CPU, idle: 5.2 ms in 60 s of 500 ms receive timeouts, about 0.31 s per hour.
- CPU, busy: 100,000 datagrams of 1 KB of another interface: 23 ms (parse and drop; the receive
  system call is not in this number). Opening with the snapshot: 0.2 ms.
- Disk: one event line is 191 B (link) to 253 B (gateway). A quiet day writes nothing (the start
  snapshot gives no events). One link loss with its changes is about 10 events, about 2 KB (an
  estimate, not measured). Upper bound with the rate limit: about 10,100 lines, 2.6 MB a day.

Limits:

- The web event list shows the kind name `rtnl` only. Text in English and Ukrainian needs
  `src/web/ui/src/format.ts`, the locales and `dist`.
- The gateway MAC hash compares within one listener run only (random key in memory).
- The listener watches the interfaces of the session start, as the other tasks do.
- Not tried on real hardware: no live cable or Wi-Fi loss.

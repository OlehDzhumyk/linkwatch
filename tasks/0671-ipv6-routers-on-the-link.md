---
id: 0671
title: "IPv6 routers on the link: how many, from which source"
status: todo
priority: p1
size: m
depends: 0670
branch:
---

## Why

A second IPv6 router in the home can take the traffic of all devices. The session stores only one gateway.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows B7 and B8, section 3.3.

## Done when

- [ ] Event `routers6` with the fields and the bound of section 3.3. The first dump gives an event, also with an empty list.
- [ ] A route with several next hops gives one router for each of them.
- [ ] The identity is the salted hash of the session. No event, log line or bundle has the address. The bundle has no hash.
- [ ] `by` says `kernel` or `user_space`. A failed dump gives `reader_state` `failed`, never an empty list.
- [ ] The dump runs at the start, at each IPv6 route message (at most 1 per second) and each 60 s, with an explicit time limit.
- [ ] Table test: two routers with one metric; a router with lifetime 0; no IPv6; 9 routers; a cut answer of the kernel.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: new `crates/lw-sense/src/routers6.rs`, new `crates/lw-sense/src/routers6/**`, new `crates/lw-run/src/routers6_task.rs`, new `crates/lw-model/src/model/routers6.rs`, `crates/lw-sense/src/rtnl_events/{parse,socket}.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0671-*.md`

---
id: 0670
title: "Addresses: failed duplicate check on IPv6, scope, age, MTU, lease renewals"
status: todo
priority: p1
size: m
depends: 0667, 0763
branch:
---

## Why

The kernel deletes an automatic IPv6 address after a failed duplicate check. The session stores nothing then. An address that stays is stored as "added", which is wrong.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), rows B1 to B6, sections 3.1 and 3.2.

## Done when

- [ ] `dad_failed` comes from `RTM_NEWADDR` and from `RTM_DELADDR` with the flag, also for an address that was never seen. A failed address gives no `self_addr_added`.
- [ ] The `rtnl` event has the optional fields `scope`, `origin`, `age_s` and `mtu`, and the changes `addr_present`, `mtu_present` and `mtu_changed`. An old program reads them as `other`.
- [ ] A link-local address gives an event with the scope `link`. It never changes `LinkState`.
- [ ] Event `lease_renewed` with the bound of section 3.1. `LeaseInfo` has the MTU option and `router_differs`.
- [ ] No event has an address. One bundle test and one guest test.
- [ ] Tests use recorded netlink bytes with addresses of RFC 5737 and RFC 3849.
- [ ] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [ ] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [ ] Rows B9 (options of a router advertisement) and B11 (count of IPv4 addresses): counts only (moved from 0677).
- [ ] A guest sees no new address, name or raw total (test).
- [ ] 0763 is done: the pack for `isp` and `landlord` is `strict`. A new address or name of this task is hidden at `strict` and has a test (owner, 2026-12-25).

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying". `--no-default-features` still passes. Bindings are generated.

Files you own: `crates/lw-sense/src/rtnl_events/**`, `crates/lw-sense/src/lease.rs`, `crates/lw-sense/src/lease/**`, `crates/lw-run/src/{rtnl_task,lease_task}.rs`, `crates/lw-model/src/model/{rtnl_event,lease}.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0670-*.md`

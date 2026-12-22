---
id: 0536
title: Public address (0225a) follow-ups: per-path ISP hop, guest test, probe gap, salt temp file
status: dropped
priority: p3
size: s
depends:
branch:
---

## Why

Review 0225 r1 (reviews/2026-12-13-0225-claude-opus-5-5.md) found no must. Owner 2026-12-13: yes to
the salted hash (who holds the session folder can test addresses against it; the hash protects
output that leaves the host).

## Done when

- [ ] f1: the class of a path reads the ISP hop of that path, not the process-wide `LiveSnapshot.isp_hop` (`crates/lw-run/src/public_addr_task.rs`). A test: wlo1 behind CGNAT, eth0 with a global hop -> wlo1 is `cgnat`. Fails on master. Before 0225b.
- [ ] f2: a row in `crates/lw-web/src/api/tests/guest_view.rs`: the guest view of a `public_addr` event has no `hash`.
- [ ] f3: a minimum gap after a recovery: a flapping path asks at most 12 times per hour.
- [ ] f5: the salt temp file opens with `create_new` (`crates/lw-store/src/addr_salt.rs`).
- [ ] f4 note for 0225b: a change while server 1 is silent can be late; "twice in a row" can span 5 min.

## How to check

Full CI on the CI host.

## Dropped

Merged (triage 0595, 2026-12-22): f1, f3 and f5 into 0598, f2 into 0488, f4 (a note) into 0600. All are still open on b841f044.

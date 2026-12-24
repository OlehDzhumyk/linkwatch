---
id: 0829
title: "Router rates: a total of 0 for one poll, a router that caches, and true texts"
status: todo
priority: p2
size: s
depends: 0826
branch:
---

## Why

Review of 0826 (`reviews/2026-12-24-0826-*`, f1 to f8). Some routers answer 0 when they cannot read the interface (`miniupnpd`, `upnpsoap.c`). The totals 3 GB, 0, 3.001 GB at 15 s then give 1600 Mbit/s in the session. Some texts promise more than the code can.

## Done when

- [ ] f3: a red test first: 3 GB, 0, 3.001 GB. No false rate in any of the four counters, and no false reset mark. A router that really starts at 0 has a rate again after some polls (test).
- [ ] f1, f6, f8: `docs/LIMITS.md`, `limits.rs` and the CHANGELOG say: the 20 % is true only when the router reads its counters during the request; a router that caches has a larger error; one overflow is enough when the total passes its old value again.
- [ ] f2, f5: the texts name the two assumptions: a reset clears all totals, and a 32-bit counter starts again at 2^32.
- [ ] f4: the texts name the condition: a poll period under 12 s and a total that needs more than 1.25 s. The session says the cause of an absent rate, if this is one small closed field; if not, a task for it.
- [ ] f7: a row with the sent total at its limit.

## How to check

The tests, each red without the change; full CI on the CI host. No golden file changes.

Files you own: `crates/lw-router/src/**`, `crates/lw-model/src/model/observer_samples.rs`, `src/web/ui/src/api/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0829-*.md`

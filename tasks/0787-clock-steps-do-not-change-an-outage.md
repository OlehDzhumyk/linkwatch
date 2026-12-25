---
id: 0787
title: "A clock step does not hide an outage and does not change its length"
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H31, H32. The line is cut for 5 s, NTP steps the clock when it returns: `observer_confirmed`, 0 network incidents. A real outage is hidden. A step inside an outage: 10 minutes back gives one episode of 1 s in place of 6 s; 1 hour forward gives two episodes. A small board without a clock battery has this at each start. Row A28 of INCIDENT-ATTRIBUTION asks for the first result; the owner accepted the change on 2026-12-23.

## Done when

- [ ] The length of an episode and the join of ticks use `mono_ns`. A record without it, and a new boot, keep the way of today.
- [ ] Probe times use the monotonic clock, so a step alone explains no failed probe. A suspend still does (control).
- [ ] The text shows the wall time of the start and the true length. The report says that the clock stepped.
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0787-*.md`

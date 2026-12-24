---
id: 0784
title: "A person turned Wi-Fi off: this is no network fault"
status: todo
priority: p1
size: m
depends: 0770
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H25, H26. Wi-Fi off for 20 s, `wifi_disconnect` with `by_ap = false`, cable good: `wifi_problem`, `network`, `medium`, trust `clean`. This is a usual event on a laptop.

## Done when

- [ ] This computer ended the connection, and nothing failed before it: no network incident. The text says that this computer ended it, not who did it.
- [ ] Control H26: probes failed or beacons were lost before the disconnect: network, as today. The time before it is a named constant with its reason.
- [ ] `rfkill` in the next `counters` record makes the evidence stronger. When it is not read, the rule works without it.
- [ ] Wi-Fi only, and Wi-Fi with a good or a bad cable, have a row each. A platform without `by_ap` keeps the answer of today.
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0784-*.md`

---
id: 0785
title: "Low memory that lasts, and a weak host sign when both paths fail"
status: todo
priority: p2
size: m
depends: 0784
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H29, H30, H38. Memory at 97 % for hours: only the first outage has the host as a suspect, because the analyzer reads the alert and not the samples. Both paths fail 1 s after `low_memory`: `network_despite_host`, `high`. Row A20 of INCIDENT-ATTRIBUTION asks for the second result; the owner accepted the change on 2026-12-23.

## Done when

- [ ] The condition is read from the host samples. The limit of 15 s for one outage stays (control H30: a long real outage stays network).
- [ ] Both paths fail with one weak sign: network, as A20. With a second host sign (`host_ms`, PSI or late ticks): not sure, confidence not `high`.
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0785-*.md`

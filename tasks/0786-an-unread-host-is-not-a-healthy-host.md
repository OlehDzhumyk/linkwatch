---
id: 0786
title: "A host that was not read is not a healthy host"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H34. Host samples with no value give origin `network`; no host samples give `unknown`. `origin_of` counts samples, not values. The trust is `clean` in both cases. A container and each new platform have this state.

## Done when

- [ ] Both cases give the same origin. A partly read host counts only for the values that it has.
- [ ] The Observer Trust Score has the reason "not known". It does not say `clean`, and `compare` (M15) and the pack have a named rule for it.
- [ ] A complete reader gives the result of today (control).
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `crates/lw-support-report/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0786-*.md`

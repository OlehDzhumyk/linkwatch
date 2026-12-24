---
id: 0771
title: "A silence that is there in good ticks proves nothing in an outage"
status: todo
priority: p1
size: m
depends: 0770
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A21, A25; rule M20.
The router answers ping for some minutes, then drops it (update, limit). Later the line fails: "All monitored paths failed at the router", `high`. The same for the provider hop: it goes silent, later the fault is farther away, and the access line gets the blame.

## Done when

- [ ] One rule for the router and for the provider hop: a silence counts only when the same hop answered in the good ticks shortly before. The window is a named constant with its reason.
- [ ] A hop that answers in some good ticks only: the limit has a table row on each side.
- [ ] The control stays right: a hop that answered until the outage names its layer.
- [ ] M17 (a limit line only) and this rule do not say two different things in one report.
- [ ] A state table comes first in the report: one row for each sequence, before code.
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0771-*.md`

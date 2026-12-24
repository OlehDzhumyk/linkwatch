---
id: 0773
title: "A partial DNS failure is not \"healthy with no drops\""
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A28.
Each second DNS query is lost for two hours: "All monitored paths are healthy with no drops recorded." Pages open slowly, and the report says that all is good.

## Done when

- [ ] The report gives the share of lost queries for each path and server class. Above a named limit the headline does not say "healthy".
- [ ] It is no outage and blames nobody by itself. One server of two that fails is named as such.
- [ ] A few lost queries in a day change nothing (row on each side of the limit). The minimum number of queries is a constant.
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0773-*.md`

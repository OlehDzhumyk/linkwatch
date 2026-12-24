---
id: 0774
title: "One dead target or a far provider is not a bad line"
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), C9, C10.
One of three internet targets is dead: "No outages, but wlo1 had loss or delay for 100% of the time". A healthy line with a delay above 150 ms has the same fate (read in the code, not tested).

## Done when

- [ ] A target that is dead while the others answer is named, and it does not count as loss of the line. It counts again when it answers.
- [ ] Two of three dead, or all: the answer of today.
- [ ] Delay: the report says that the usual delay of this line is long. It is "degraded" only against its own usual level. The first hours without such a level say so.
- [ ] A line that became slow during the session is still `degraded` (control).
- [ ] A state table comes first in the report: one row for each sequence, before code.
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0774-*.md`

---
id: 0776
title: "Many short losses are not one long outage"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23), read in the code only. Row C11 of [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
One second is lost every few seconds. The bad ticks are joined to one episode, and its duration has the good seconds too. C12: an outage at the start or the end of a session shows its measured length as a fact.

## Done when

- [ ] First prove both with a test. If a claim is false, correct the row and stop.
- [ ] A joined episode says how many seconds were bad and how many good, wherever its duration is shown.
- [ ] An outage that is open at the first or the last tick says "at least".
- [ ] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0776-*.md`

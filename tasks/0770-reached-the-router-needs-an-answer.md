---
id: 0770
title: "\"All paths reached the router\" needs an answer of the router"
status: done
priority: p1
size: m
depends:
branch: t3/task-0770
---

## Why

Found by the audit of the negative scenarios (2026-12-23) with synthetic samples; the coordinator repeated the test with the same result. Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md), A19, A20; rule M19.
The router hangs and the links stay up. The session starts, or the monitor restarts, inside this outage: "All paths reached the router but failed beyond it", `high`. A router that never answers ping and then hangs: "issue is on the access line", `high`. No packet reached the router. A person then calls the provider for a fault at home.
One path has the right rule since ADR 0010: it needs the proof that the router answered.

## Done when

- [x] Two or more paths use the same evidence rule as one path. Without it: router and line are not separated, confidence not `high`.
- [x] The decision about a restart is written down: what the new run may keep from the run before it, and for how long. An old answer never proves a new tick.
- [x] Cases: start inside the outage; restart 60 s into it; a router that never answers ping; one path with evidence and one without; the control (answer, then outage in the same run) stays `router_problem`.
- [x] ADR 0010 gets a follow-up or a new ADR.
- [x] A state table comes first in the report: one row for each sequence, before code.
- [x] Live and offline give the same answer. Every surface of AGENTS.md (headline, Markdown, pack, web text in English and Ukrainian, alerts) is named in the report.

## How to check

Each named case is a test with the exact headline, red without the change: samples through `PathClassifier`, `Analyzer` and `verdict::headline`. Full CI, then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained (AGENTS.md rule 3).

Files you own: `crates/lw-core/src/classify.rs`, `crates/lw-core/src/classify/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/adr/**`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0770-*.md`

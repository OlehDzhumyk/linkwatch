---
id: 0801
title: "A store that cannot write says so at once"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23). Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
D16. A read-only session folder or day file: the start is OK, the lines are lost, and only a counter and the journal say it. This is a trial of the audit; the coordinator did not repeat it.

## Done when

- [ ] At the start: a clear refusal or a clear warning, by a state table. During the run: the page and `check` say that nothing is stored.
- [ ] The live page does not say "All OK" without this line.

## How to check

Each box is a test, red without the change. The checks of AGENTS.md "Verifying".

Files you own: `crates/lw-store/**`, `crates/lw-run/**`, `crates/lw-check/**`, `docs/FAILURE-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0801-*.md`

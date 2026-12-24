---
id: 0789
title: "`check` says when the \"router\" is only a virtual bridge"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H37, read in the code only. In a container or a virtual machine with NAT the gateway is the bridge of the host, and it always answers. A fault of the real router then looks like a fault of the line.

## Done when

- [ ] `check` and the session note say: the router of the home is not measured. The rule names the interface kinds; unknown stays unknown.
- [ ] The headline of such a session makes no statement about the router.
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-check/**`, `crates/lw-sense/src/link/**`, `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0789-*.md`

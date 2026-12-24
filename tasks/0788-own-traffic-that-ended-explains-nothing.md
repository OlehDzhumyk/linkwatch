---
id: 0788
title: "Own traffic that ended before the outage does not explain it"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Found by the audit of the scenarios of the measuring computer (2026-12-23) with synthetic sessions; the coordinator repeated the trial with the same result. Rows: [docs/HOST-ISOLATION-SCENARIOS.md](../docs/HOST-ISOLATION-SCENARIOS.md).
H33, H4. Download for 40 s, then the line is cut for 10 s: `observer_confirmed`, 0 network incidents. The same up to 12 s. A real outage is hidden, because the cut also stops the download.

## Done when

- [ ] The time that own traffic explains ends soon after the traffic ends. The limit is a named constant with its reason.
- [ ] One path, nothing else known: cause not known or network with low confidence, never `observer_confirmed`.
- [ ] H4 stays: loss while the traffic goes on belongs to the host (control).
- [ ] Live and offline give the same answer. A state table comes first in the report, one row for each sequence.

## How to check

Each row is a test, red without the change. The checks of AGENTS.md "Verifying", then `scripts/verify-changed.sh` with the local fixtures; each golden diff is explained.

Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/src/verdict/**`, `docs/HOST-ISOLATION-SCENARIOS.md`, `docs/FAILURE-SCENARIOS.md`, `docs/INCIDENT-ATTRIBUTION.md`, `CHANGELOG.md`, `tasks/0788-*.md`

---
id: 0802
title: "Compression checks the old `.gz` before it deletes the plain file"
status: done
priority: p2
size: s
depends:
branch: t3/task-0802
---

## Why

Found by the audit of the negative scenarios (2026-12-23). Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
D12. A damaged `.gz` and a good plain file of the same day: after a new start the good file is gone. Trial of the audit: 3600 good lines, 1778 readable after it. The coordinator did not repeat it.

## Done when

- [x] The plain file goes away only after the new `.gz` was read back and has all its lines.
- [x] A stop at each step of the exchange loses no line (table).

## How to check

Each box is a test, red without the change. The checks of AGENTS.md "Verifying".

Files you own: `crates/lw-store/**`, `docs/FAILURE-SCENARIOS.md`, `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0802-*.md`

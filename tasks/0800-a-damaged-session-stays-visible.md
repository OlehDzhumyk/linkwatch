---
id: 0800
title: "A session with a damaged `meta.json` stays visible and is not overwritten"
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Found by the audit of the negative scenarios (2026-12-23). Rows: [docs/FAILURE-SCENARIOS.md](../docs/FAILURE-SCENARIOS.md).
D11. The coordinator repeated the first part: with a cut `meta.json` the list has 0 sessions in place of 1, without a word. By the trial of the audit, a new session with the same id then writes over the file.

## Done when

- [ ] The list shows the session with a note. The records are readable when they do not need the meta file.
- [ ] A new start never writes over a damaged `meta.json`: it keeps the old file and takes another id.
- [ ] Retention and the disk limit still count the folder.

## How to check

Each box is a test, red without the change. The checks of AGENTS.md "Verifying".

Files you own: `crates/lw-store/**`, `crates/lw-session/**`, `docs/FAILURE-SCENARIOS.md`, `CHANGELOG.md`, `tasks/0800-*.md`

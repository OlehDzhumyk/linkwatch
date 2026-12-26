---
id: 0861
title: "A mark of the person has a kind and an end"
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), P4). A mark has a time and a free note only. Almost no truth about real outages exists, and each month without it is lost. "I restart the router now" is a planned experiment with a known cause.

## Done when

- [ ] An optional kind from a short fixed list: router restarted, power cut, device moved, heavy use, known fault of the provider, other. An optional end.
- [ ] The CLI can set both. The web API accepts both; the web page does not change.
- [ ] An old mark, an old request file and an old reader still work (compatibility test).
- [ ] The kind follows the privacy rule of the mark: only the roles that see the note see it (test).
- [ ] Collect only: no verdict and no finding reads the kind.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: `crates/lw-model/src/model/mark.rs`, the `mark` command and its intake, `docs/design/canary-mark-and-stats.md`, `CHANGELOG.md`, `tasks/0861-*.md`

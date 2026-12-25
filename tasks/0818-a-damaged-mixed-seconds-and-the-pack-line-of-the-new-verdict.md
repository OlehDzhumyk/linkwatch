---
id: 0818
title: "A damaged mixed_seconds keeps the total, and a pack of sessions keeps the line of the new verdict"
status: dropped
priority: p3
size: s
depends: 0770
branch:
---

## Why

Round 2 of the review of 0770 (`reviews/2026-12-23-0770-claude-opus-5-6-r2.md`, f2 and f3). Both effects are small.

## Done when

- [ ] `mixed_seconds` is used only when it has the two known names and their sum is `mixed`. Without this, `mixed: 6`, `all_ok: 9`, `mixed_seconds: {}` loses the 6 s.
- [ ] A pack of two sessions, each with one `router_or_beyond` outage and no known ISP hop, has the line `f_router_or_beyond` for each session. Today it has this line only for one session.
- [ ] One test for each, red without the change.

## How to check

`cargo test -p lw-model -p lw-support-report`, then the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-model/src/model/verdict_stored.rs`, `crates/lw-model/src/model/verdict_stored_tests.rs`, `crates/lw-support-report/src/**`, `CHANGELOG.md`, `tasks/0818-*.md`

## Dropped

2026-12-25: moved to 0817

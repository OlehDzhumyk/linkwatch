---
id: 0367
title: "Pack rules left in lw-support-report move to lw-core pack_rules"
status: done
priority: p2
size: s
depends: 0349
branch: t3/task-0367-on-base
---

## Why

Wave 4 Opus review of 0348+0349 (2026-12-07). 0349 moved the band rules to
`crates/lw-core/src/pack_rules.rs`, but three rules stay in `crates/lw-support-report/`: the ask
gates, the point status, and the evening surge. A surface must hold no rules (AGENTS.md layers).
Also `docs/ARCHITECTURE.md` does not list `pack_rules`.

## Done when

- [x] Ask gates, point status and evening surge live in `lw-core` `pack_rules`; the pack crate formats only.
- [x] `docs/ARCHITECTURE.md` lists `pack_rules`.
- [x] No golden change (refactor).

## How to check

`ak ci remote`; the coordinator runs the local golden check at merge.

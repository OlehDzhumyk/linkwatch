---
id: 0123
title: W11: per-crate disallowed-methods; remove the ast-grep bridge rules
status: todo
priority: p1
size: s
depends: 0122, 0106
branch: 
---

## Why

After the split, clippy `disallowed-methods` per crate replaces the ast-grep bridge (G5).

## Done when

- [ ] `lw-core` bans `Utc::now`, `chrono::Local`, `std::fs` and `Command` with clippy `disallowed-methods`.
- [ ] Other crates have their own lists where needed.
- [ ] The ast-grep bridge rules and their tests are removed.
- [ ] Remove `tools/check-rule-globs.py`, its test and its CI steps with the rules (until then, keep the rule globs on the new crate paths).
- [ ] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Add `Utc::now()` to `lw-core` in a scratch branch; clippy fails.

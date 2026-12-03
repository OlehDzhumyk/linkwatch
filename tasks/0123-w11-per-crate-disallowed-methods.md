---
id: 0123
title: W11: per-crate disallowed-methods; remove the ast-grep bridge rules
status: blocked
priority: p1
size: s
depends: 0122, 0106
branch: t3/target-architecture-one-pass
---

## Why

After the split, clippy `disallowed-methods` per crate replaces the ast-grep bridge (G5).

Done in task 0213, except one line: `tools/check-rule-globs.py` and its test are still in the
repository (`tools/**` was closed for 0213). They run in no CI step. Open: delete the two files.

## Done when

- [x] `lw-core` bans `Utc::now`, `chrono::Local`, `std::fs` and `Command` with clippy `disallowed-methods`.
- [x] Other crates have their own lists where needed.
- [x] The ast-grep bridge rules and their tests are removed.
- [ ] Remove `tools/check-rule-globs.py`, its test and its CI steps with the rules (until then, keep the rule globs on the new crate paths).
- [x] A pure move carries no `Baseline-change:` trailer: a re-key is not growth.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Add `Utc::now()` to `lw-core` in a scratch branch; clippy fails.

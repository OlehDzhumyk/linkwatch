---
id: 0182
title: H8: merge.sh test-removal check and --owns glob semantics (review 2)
status: done
priority: p2
size: s
depends: 0181
branch:
---

## Why

PARKED (owner, 2026-12-03): no more tooling work in linkwatch; agent-kit (`ak`) will replace the tools.

Opus review 2026-12-02, CONFIRMED. (1) `.claude/skills/merge-agent/merge.sh:84` test-removal check
misses shell tests: `git rm .claude/hooks/guard.test.sh` (or `merge.test.sh`,
`tools/test_privacy_check.sh`) passes (regex has `.test.[jt]s` and `test_*.py` only); deleting the
line `#[cfg(test)] mod tests;` keeps the `#[test]` attributes so the counts do not change; renaming
a test file out of `tests/` is `R`, not `D`. Fix: compare the list of tests before and after the
merge (`cargo nextest list` needs Docker: use the cheapest check that sees all three inputs; a
file-pattern list that includes `*.test.sh`, `test_*.sh` and a `git diff -M` rename check is the
fallback). (2) `merge.sh:70`: in `case`, `*` matches `/`, so an owned `src/*.rs` owns every `.rs`
under `src/`, and every backticked word on the "Files you own:" line is a glob. Use path semantics
(`fnmatch` in a small python3 call, `**` for deeper). (3) `merge.sh:182-184`: the check for conflict
markers in `CHANGELOG.md` is dead (`.gitattributes` has `merge=union`): delete it (subtraction),
keep the repeated-heading warning. (4) Rules-map row C4a says more than the gate enforces: make the
row say what it does after the fix. Model: Sonnet. Kind: tooling.

## Done when

- [x] Dropped by the owner 2026-12-09 (D7); the items below are not done.
- (not done) Rows in `.claude/skills/merge-agent/merge.test.sh`, failing on the old script: shell test removed, `#[cfg(test)] mod` line removed, test file renamed out of `tests/`, `src/*.rs` owning only one level.
- (not done) The dead marker check is deleted (lines counted). Rules-map C4a matches. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0182 scripts/ci.sh --docker` passes.
Files you own: `.claude/skills/merge-agent/**`, `docs/process/rules-map.md` (row C4a), `CHANGELOG.md`, `tasks/done/0182-*.md`. After 0181 (same hooks folder rows in rules-map).

## Outcome

Dropped by the owner 2026-12-09 (questionnaire D7): not done, no work. `ak merge` replaced merge.sh.

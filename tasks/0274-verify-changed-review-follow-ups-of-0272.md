---
id: 0274
title: "Process, scripts and docs: open small items (verify-changed follow-ups of 0272, triage 0595)"
status: done
priority: p2
size: s
depends:
branch: t3/task-0274
---

## Why

Cross-model review of 0272, 2026-12-06: no must-fix is open; these gaps are.

## Done when

- [x] Shallow clone: `origin/master` without a merge-base does not give "nothing to compile".
- [x] A test fails if cross-crate `git mv` drops the source crate, and if a failed phase gives exit 0.
- [x] A failed `tar` on the source side of the copy in `scripts/verify-changed.sh` fails the run.
- [x] A renamed UI user crate selects the whole workspace.
- [x] The task or the script says which single-feature sets and no-default tests are not run.

Moved here by the triage 0595
- [x] The header of `scripts/verify-changed.sh` states one checkout per target volume: a run removes the `wt/*` folders that `git worktree list` of this checkout does not show (0366).
- [x] `docs/adr/0007-*.md`: the sentence "`compare` takes `SessionResult` values" (lines 25-26) belongs to W3, not to W4 (0185).
- [x] `effort: high` in `.claude/agents/architecture-reviewer.md` and `quality-reviewer.md`; `effort: medium` in `golden-diff-explainer.md` (0290).
- [x] `edition` in `rustfmt.toml` replaces the python walk in `.claude/hooks/format-rs.sh`; the format rows of `guard.test.sh` stay green (0183).
- [x] The `_typos.toml` comment names no router vendor (0297).
- [x] The per-address share of link-local (fe80) peers has a doc line: all of them share one /64, so they share 32 connections (`docs/LIMITS.md`, the doc of `PEER_V6_PREFIX` in `crates/lw-web/src/limits.rs:107-113`) (0506 r1 f1).
- [x] The downgrade note of the changelog names the 5 new `HostAlertKind` values: 1.0.0 reads them as `Other` and counts a canary failure (0537, neon C f3). The references "0483 r1 f1" and "f5b" are on the right lines (0535 f3).
- [x] Owned files: `scripts/verify-changed.sh`, `scripts/verify-changed.test.sh`, `docs/adr/0007-*.md`, `docs/LIMITS.md`, `.claude/agents/**`, `.claude/hooks/**`, `rustfmt.toml`, `_typos.toml`, `crates/lw-web/src/limits.rs`, `CHANGELOG.md`, `tasks/0274-*.md`

Moved to 0611: the two `tar` copies in `scripts/ci.sh`.

## How to check

`sh scripts/verify-changed.test.sh`

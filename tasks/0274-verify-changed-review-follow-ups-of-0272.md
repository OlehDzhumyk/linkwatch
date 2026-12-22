---
id: 0274
title: "Process, scripts and docs: open small items (verify-changed follow-ups of 0272, triage 0595)"
status: todo
priority: p2
size: s
depends:
branch:
---

## Why

Cross-model review of 0272, 2026-12-06: no must-fix is open; these gaps are.

## Done when

- [ ] Shallow clone: `origin/master` without a merge-base does not give "nothing to compile".
- [ ] A test fails if cross-crate `git mv` drops the source crate, and if a failed phase gives exit 0.
- [ ] A failed `tar` on the source side of the copy fails the run (also in scripts/ci.sh).
- [ ] A renamed UI user crate selects the whole workspace.
- [ ] The task or the script says which single-feature sets and no-default tests are not run.

Moved here by the triage 0595
- [ ] The header of `scripts/verify-changed.sh` states one checkout per target volume: a run removes the `wt/*` folders that `git worktree list` of this checkout does not show (0366).
- [ ] `docs/adr/0007-*.md`: the sentence "`compare` takes `SessionResult` values" (lines 25-26) belongs to W3, not to W4 (0185).
- [ ] `effort: high` in `.claude/agents/architecture-reviewer.md` and `quality-reviewer.md`; `effort: medium` in `golden-diff-explainer.md` (0290).
- [ ] `edition` in `rustfmt.toml` replaces the python walk in `.claude/hooks/format-rs.sh`; the format rows of `guard.test.sh` stay green (0183).
- [ ] The `_typos.toml` comment names no router vendor (0297).
- [ ] The per-address share of link-local (fe80) peers has a doc line: all of them share one /64, so they share 32 connections (`docs/LIMITS.md`, the doc of `PEER_V6_PREFIX` in `crates/lw-web/src/limits.rs:107-113`) (0506 r1 f1).
- [ ] The downgrade note of the changelog names the 5 new `HostAlertKind` values: 1.0.0 reads them as `Other` and counts a canary failure (0537, neon C f3). The references "0483 r1 f1" and "f5b" are on the right lines (0535 f3).
- [ ] Owned files: `scripts/verify-changed.sh`, `scripts/verify-changed.test.sh`, `docs/adr/0007-*.md`, `docs/LIMITS.md`, `.claude/agents/**`, `.claude/hooks/**`, `rustfmt.toml`, `_typos.toml`, `crates/lw-web/src/limits.rs`, `CHANGELOG.md`, `tasks/0274-*.md`

The `scripts/ci.sh` half of the `tar` box is a CI file: ask the owner first.

## How to check

`sh scripts/verify-changed.test.sh`

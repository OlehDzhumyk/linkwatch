---
id: 0292
title: "Merge gates miss a disabled test module and edits of CI and gate files"
status: dropped
priority: p2
size: s
depends: 0289
branch:
---

## Why

> Blocked 2026-12-06: moved to agent-kit (0167 cases f-h, 0162 gate_paths). The work is on branch
> `t3/implement-task-0292-on-base` (green, 123 merge tests) as a reference for ak; it will not merge, because
> `.claude/skills/merge-agent` is deleted when the ak chain 0167 -> 0162 -> 0169 lands (task 0302).

Opus review 7 (2026-12-06, range 640fa34..551be19), quality 2, 3, 5, 6. `gates.py` counts only `#[test]` lines: a removed `mod tests;` or an added `#[ignore]` passes. `scripts/ci.sh`, workflows, `tools/check-*.py`, `.claude/hooks/**` and the merge skill are not gate files. `.rs` with a NUL byte is binary for `git diff` (add `--text`). GitHub CI has no generic privacy scan now (PLAUSIBLE). Risk path: second-family review. Model: Opus.

## Done when

- [ ] A test row per gap in `merge.test.sh`; each fails on Base.
- [ ] Gate files need `--allow-config-change`.
- [ ] CHANGELOG.
- [ ] Owned files: .claude/skills/merge-agent/**, .github/workflows/**, CHANGELOG.md, tasks/0292-*.md

## How to check

`sh .claude/skills/merge-agent/merge.test.sh`

## Dropped

Its gates were in merge.test.sh, which is gone (ea09c1c3). .agent-kit.toml [merge] gate_paths now lists the gate files. A gap in ak merge goes to .git/ak-feedback.md (task 0516, C1).

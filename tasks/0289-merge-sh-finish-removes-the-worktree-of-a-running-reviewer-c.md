---
id: 0289
title: "merge.sh --finish removes the worktree of a running reviewer (clean, branch already in master)"
status: done
priority: p2
size: xs
depends: 0277
branch:
---

## Why

2026-12-06: `merge.sh --finish` removed the worktree and branch of a read-only reviewer that was
still running: a new T3 worktree is clean and its branch is an ancestor of HEAD.

## Done when

- [x] `--finish` removes only worktrees of branches that this series merged (named in a merge commit).
- [x] A test row: a clean worktree with a branch at an old master commit stays.
- [x] Owned files: .claude/skills/merge-agent/**, CHANGELOG.md, tasks/*.md

## How to check

`sh .claude/skills/merge-agent/merge.test.sh`

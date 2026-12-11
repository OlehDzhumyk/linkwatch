---
id: 0107
title: G6: commit trailer check (Golden-change, Baseline-change)
status: done
priority: p2
size: s
depends: 
branch: t3/ci-ast-grep-trailer-gates
---

## Why

A golden file or the size baseline must not change without a stated reason (AGENTS.md, rule 3).

## Done when

- [x] A commit that changes `expect*.json` or `snapshot*.json` has a `Golden-change:` trailer.
- [x] A commit that changes `tools/size-baseline.json` has a `Baseline-change:` trailer.
- [x] CI checks the trailers on the branch range; the check has a test.

## How to check

Run the check on a range with a golden change and no trailer; it fails.

---
id: 0107
title: G6: commit trailer check (Golden-change, Baseline-change)
status: todo
priority: p2
size: s
depends: 
branch: 
---

## Why

A golden file or the size baseline must not change without a stated reason (AGENTS.md, rule 3).

## Done when

- [ ] A commit that changes `expect*.json` or `snapshot*.json` has a `Golden-change:` trailer.
- [ ] A commit that changes `tools/size-baseline.json` has a `Baseline-change:` trailer.
- [ ] CI checks the trailers on the branch range; the check has a test.

## How to check

Run the check on a range with a golden change and no trailer; it fails.

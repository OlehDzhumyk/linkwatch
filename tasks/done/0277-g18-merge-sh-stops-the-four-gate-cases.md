---
id: 0277
title: G18: merge.sh stops the four gate cases
status: done
priority: p1
size: s
depends:
branch:
---

## Why

Owner yes, 2026-12-06. The same merge script template had these gaps in another project
(agent-kit, private: templates/scripts/merge-agent.sh and its test, commit b5b95d9). Not yet
checked here. Run before 0265. Risk path: Opus worker, second-family review.

## Done when

- [x] A test for each case that fails first, or shows that merge.sh already stops it:
- [x] a branch deletes a root `test_*.py`;
- [x] a branch is empty;
- [x] a branch raises a ratchet baseline;
- [x] a branch changes linter or compiler config, or `[lints]` in a Cargo.toml; a plain dependency bump passes.
- [x] Owned files: .claude/skills/merge-agent/merge.sh, .claude/skills/merge-agent/merge.test.sh, docs/process/coordinator.md, CHANGELOG.md, tasks/*.md

## How to check

`sh .claude/skills/merge-agent/merge.test.sh`

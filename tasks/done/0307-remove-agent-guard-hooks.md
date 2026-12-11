---
id: 0307
title: "Remove the agent guard hooks; rely on the permission classifier, deny rows, CI and lefthook"
status: done
priority: p2
size: s
depends:
branch: t3/night-run-wave-6
---

## Why

Owner, 2026-12-06: "remove the whole guard.sh part; we rely on the built-in classifier and on green CI with
lefthook"; then also guard-edit.sh ("the classifier catches it"); lefthook confirmed, so
tools/install-hooks.sh goes too.

## Done when

- [x] guard.sh, guard_git.py, guard-edit.sh, tools/install-hooks.sh removed; no PreToolUse hook in .claude/settings.json; deny rows kept (force push, .env).
- [x] Remaining hook tests pass (`guard tests: 52 ok`); rules-map H1b, H2, H4, H5, H6a, C7, ADR 0005, AGENTS.md, CHANGELOG say what checks each rule now.
- [x] Owned files: .claude/hooks/guard.sh, .claude/hooks/guard_git.py, .claude/hooks/guard-edit.sh, .claude/hooks/guard.test.sh, .claude/hooks/stop-verify.sh, .claude/settings.json, tools/install-hooks.sh, docs/process/rules-map.md, docs/adr/0005-verify-in-docker-not-on-the-measuring-host.md, AGENTS.md, CHANGELOG.md, _typos.toml, tasks/done/0307-*.md

## How to check

`sh .claude/hooks/guard.test.sh`

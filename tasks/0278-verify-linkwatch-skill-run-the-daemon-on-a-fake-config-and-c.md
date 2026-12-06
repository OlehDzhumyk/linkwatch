---
id: 0278
title: verify-linkwatch skill: run the daemon on a fake config and check the live API and a report
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Owner yes, 2026-12-06. Tests check parts; nothing checks the running program as a whole. Run
before the release candidate check (0244).

## Done when

- [ ] A project skill `verify-linkwatch` starts the daemon with a fake config, in Docker.
- [ ] It checks the expected output of the live API and of one report, and fails on a wrong value.
- [ ] It saves evidence outside the tree and prints a one-line result.
- [ ] No private data in the config, the evidence rules or the skill.

## How to check

Run it on `master` (passes) and on a build with one changed headline (fails).

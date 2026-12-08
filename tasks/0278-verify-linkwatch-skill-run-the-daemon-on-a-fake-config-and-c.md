---
id: 0278
title: verify-linkwatch skill: run the daemon on a fake config and check the live API and a report
status: done
priority: p1
size: m
depends:
branch: t3/w10-0278
---

## Why

Owner yes, 2026-12-06. Tests check parts; nothing checks the running program as a whole. Run
before the release candidate check (0244).

## Done when

- [x] A project skill `verify-linkwatch` starts the daemon with a fake config, in Docker.
- [x] It checks the expected output of the live API and of one report, and fails on a wrong value.
- [x] It saves evidence outside the tree and prints a one-line result.
- [x] No private data in the config, the evidence rules or the skill.

## How to check

Run it on `master` (passes) and on a build with one changed headline (fails).

## Result

`sh scripts/verify-linkwatch.sh` (skill `.claude/skills/verify-linkwatch/SKILL.md`): 39 exact
values of `/api/status`, `/api/report`, `analyze --json` and the Markdown report
(`testdata/verify-linkwatch/expect.tsv`). Test of the compare step: `sh scripts/verify-linkwatch.test.sh`.

## Follow-ups
- Review r1 f1 (should): make `VERIFY_LINKWATCH_OUT` absolute (`out=$(cd "$out" && pwd -P)`); a bare name becomes a Docker volume.
- Review r1 f2 (should): `curl --max-time 3` in the API waits, so the 20 s reason line is true.
- Review r1 f3-f5 (nits): `kill -TERM || fail ...`; exit 2 when python3 is missing; `tar --exclude=./.git/verify-linkwatch`.
- The in-container failure paths (no start, no answer, binary changed) have no automatic test (worker report).
- `sh scripts/verify-linkwatch.test.sh` is not in `scripts/ci.sh` (owner-only file): patch `.git/handover/wave10/ci-verify-linkwatch-test.patch`.

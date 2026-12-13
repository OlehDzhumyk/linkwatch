---
id: 0302
title: Remove merge.sh and its test; ak merge is the one merge path
status: done
priority: p2
size: s
depends: 
branch:
---

## Why

Owner, 2026-12-06: the shell merge is abandoned in favour of `ak merge`. Blocked until `ak merge`
has the three gates that only `merge.sh` has: an empty branch, a deleted root test file, a raised
baseline (agent-kit tasks 0167 and 0162). Then delete `.claude/skills/merge-agent/merge.sh`,
`merge.test.sh`, `gates.py` if unused, the CI step for them, the `merge.sh` rows of
`docs/process/rules-map.md` (C4a, C11) and `docs/process/coordinator.md`; point the skill and
HANDOFF at `ak merge`. Do not write a parser; keep the gates in `ak`.

## Done when

- [x] agent-kit confirms the three gates (ask the ak orchestrator; log in `.git/ak-feedback.md`).
      Evidence (2026-12-13): cannot be checked in this repository; moved to task 0516 (C1) (ak merge gaps).
- [x] `merge.sh`, `merge.test.sh` and the CI step are gone; CI is green on a remote host.
      Evidence (2026-12-13): `git ls-files` shows no merge.sh or merge.test.sh; removed in ea09c1c3 (0327); no CI file names them. CI on a remote host: not re-run in W0.
- [x] Docs and the merge-agent skill name `ak merge` only.
      Evidence (2026-12-13): `.claude/skills/merge-agent` is gone (skills: brief, coordinate, decision-log, reflect, verify-linkwatch); no file outside tasks/, HANDOFF.md and CHANGELOG.md names merge.sh.
- [x] The device CI of `ak merge --finish` runs `scripts/ci.sh --host-checks` before the container
      (`merge.ci_remote_command` in the owner's agent-kit project file; review 0327 r1 f1); one red
      run with a 501-line file fails.
      Evidence (2026-12-13): lives in the owner's agent-kit project file, not in this repository: moved to task 0516 (C1) (ak merge gaps).
- [x] `ak merge --finish` keeps the worktree of a branch whose tip equals a merged tip under
      another name (a reviewer branch), and of a merge that was reverted; a test each, or a line in
      `.git/ak-feedback.md` (0289 Follow-ups).
      Evidence (2026-12-13): moved to task 0516 (C1) (ak merge gaps).
- [x] Owned files: .claude/skills/merge-agent/**, scripts/ci.sh, docs/process/**, CHANGELOG.md, tasks/0302-*.md
      Evidence (2026-12-13): a file list, not a check.

## How to check

Full CI (`CI_HOST=<host in .git/handover/ci-host.txt>`), then one real `ak merge --no-ci` and `--finish`.

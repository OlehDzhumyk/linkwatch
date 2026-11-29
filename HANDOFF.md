# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `tools/tasks.py next`, `tools/tasks.py list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-29.

- `master` is at 76cb64e and is pushed.
- CI is green: 584 tests (571 without features).
- Running now: G0 (task 0100) and F3 (task 0101).
- Running now: an Opus quality review of F1 and F2.

## Done

(Since the last release. One line each: task id, what, commit.)

- 0090 F1: one headline rule in the web, live line cap, no data loss.
- 0091 F2: deterministic time zone, fail-closed attribution, accuracy fixes.

## Running now

(One line each: task id, agent or branch, what it should return.)

- 0100 G0 faster CI.
- 0101 F3 support-pack redaction.
- Opus quality review of F1 and F2: findings come back as must-fix or task.

## Next

(In order. Normally the output of `tools/tasks.py next`.)

1. Merge G0 and F3 when they finish. Run `scripts/ci.sh --docker` after each merge.
2. Fix the must-fix findings of the F1 and F2 review.
3. Continue with `tools/tasks.py next`.

# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `tools/tasks.py next`, `tools/tasks.py list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-29.

- `master` is at 0e6b752 and is pushed.
- CI is green: 605 tests (592 without features); fmt, guard tests, machete, typos, zizmor,
  actionlint, cargo-deny run in CI. Warm Docker CI is about 1.5 min.
- Docker volumes need the CI tools once: `scripts/install-ci-tools.sh` (header has the command).

## Done

(Since the last release. One line each: task id, what, commit.)

- 0090 F1: one headline rule in the web, live line cap, no data loss.
- 0091 F2: deterministic time zone, fail-closed attribution, accuracy fixes.
- 0100 G0: faster CI (dev-profile tests, one clippy run, nextest).
- 0101 F3: support-pack redaction gaps, scan caps keep newest, live verdict only on the running session.
- 0136 F4: should-fix items of the F1+F2 review.
- 0102-0105 G1-G4: fmt check, guard hardening, hygiene tools, cargo-deny (0e6b752).

## Running now

(One line each: task id, agent or branch, what it should return.)

- 0106+0107 G5+G6: ast-grep core purity rules, commit trailer check.
- 0108 G7: TZ/locale golden rerun, proptest invariants, locale-code coverage, no Russian letters.

## Next

(In order. Normally the output of `tools/tasks.py next`.)

1. Merge G5+G6, then G7. Run `scripts/ci.sh --docker` after each merge.
2. Opus architecture + quality review (4+ branches merged since the last one).
3. G8-G11, then the workspace split W1-W11 (`tools/tasks.py next`).

# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `tools/tasks.py next`, `tools/tasks.py list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-30. Done work is in the task files (`tools/tasks.py list --status done`) and
CHANGELOG; this file lists only what is running and what comes next.

- `master` is at 44d975c and is pushed. Docker CI green at ff716d1: 609 tests (596 without features).
- Gates in CI: clippy, size ratchet, fmt, guard tests, machete, typos, zizmor, actionlint,
  cargo-deny, ast-grep core purity, commit trailers, TZ/locale rerun, proptest, locale coverage.
- Docker volumes need the CI tools once: `scripts/install-ci-tools.sh` (header has the command).
- Hooks block only `.env` access, lab builds, Docker stop/rm, agent push, `--no-verify`. Golden and baseline changes are checked by CI trailers.

## Running now

- 0126 L1: honest upstream verdict (Opus).
- Opus review of 893adbd..f7b6fa5 (Z1, G12, F5, L8+L5, G9).

## Next

1. Merge L1; CI after the merge. G9 merged; CI green at f7b6fa5.
2. Opus quality review (due after L8+L5 and G9: Z1, G12, F5, L8, G9 since the last one) after 4-5 merged branches (owner rule, 2026-11-30).
4. Workspace split W1-W11, then S1, logic L1-L9, R1, P1 release.
5. G8, G10, G11 only if cheap; they are p3.

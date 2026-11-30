# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Work items are task files: `tools/tasks.py next`, `tools/tasks.py list` (see `tasks/README.md`).
Write no personal data here (the repository is public).

## State

Updated: 2026-11-29. Done work is in the task files (`tools/tasks.py list --status done`) and
CHANGELOG; this file lists only what is running and what comes next.

- `master` is at 893adbd and is pushed. Docker CI green: 609 tests (596 without features).
- Gates in CI: clippy, size ratchet, fmt, guard tests, machete, typos, zizmor, actionlint,
  cargo-deny, ast-grep core purity, commit trailers, TZ/locale rerun, proptest, locale coverage.
- Docker volumes need the CI tools once: `scripts/install-ci-tools.sh` (header has the command).
- Hooks block only `.env` access, lab builds, Docker stop/rm, agent push, `--no-verify`. Golden and baseline changes are checked by CI trailers.

## Running now

- 0138 G12: close the gate bypasses found by the architecture review (Opus).
- 0139 Z1: size debt after rustfmt (analyze/mod.rs, attribution.rs, i18n.rs, long functions).
- Opus quality review of 76cb64e..893adbd.

## Next

1. Merge G12 and Z1; CI after each merge.
2. Owner decision on 0137 L8 (golden change). Then L8 and L5 before W3.
3. G8-G11, then the workspace split W1-W11 (`tools/tasks.py next`).

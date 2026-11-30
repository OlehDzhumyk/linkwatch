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
- 2026-11-30 coordinator tools (merge 8a82cbe, **not pushed yet**): `scripts/ci.sh --docker` waits for one
  of `CI_SLOTS` (2) build slots, so 3–4 agents may run; `merge.sh` prints only the CI result (log in a
  file), stops when a merge removes tests, and merges a series with one CI (`--no-ci` per branch, then
  `--finish`); `tools/check-scenarios.py` enforces INCIDENT-ATTRIBUTION §7 ↔ `aNN_` tests (FAILURE-SCENARIOS
  report-only, task 0151); briefs have `Stop when` / `Resume` lines (docs/process/coordinator.md).

## Running now

Wave of 2026-11-30 (base fcfaccc; 0146 merged, CI green, pushed). Merge as one series.
- 0147+0148+0149 review fixes (Sonnet), branch `t3/review-fixes-stall-basic-auth`.
- 0150 L13 support wording, headline rule, O(n²) scan (Opus), branch `t3/review-nits-support-headline-perf`.
- 0151 FAILURE-SCENARIOS `fs_` test ids (Sonnet), branch `t3/failure-scenarios-linked-to-tests`.

## Next

1. Series-merge the wave above, then W3 (0115, Opus, alone: it moves core files). Merged since the last review (90983be): W1+W2, 0146. L9 merged; CI green at 90983be (618 tests). L1 merged; CI green (614 tests). Review of 893adbd..f7b6fa5 done (tasks 0142-0145).
2. Next Opus review after 4-5 more merged branches (count from L1) after 4-5 merged branches (owner rule, 2026-11-30).
4. Workspace split W1-W11, then S1, logic L1-L9, R1, P1 release.
5. G8, G10, G11 only if cheap; they are p3.

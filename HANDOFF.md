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

Nothing. Master 3ae227e pushed: W3 lw-core merged (classify, analyze, verdict, compare in
crates/lw-core; upward-import ast-grep rules removed, the compiler enforces it); CI green, 640 tests.
Owner to check: 0154 threshold `LOCATED_SHARE_MIN` = 1/3; 0153 host-stall alert has its own key.
Freeze: no new process mechanisms until 2026-12-16, then the owner measures (owner, 2026-12-02). Wave A running: 0116 (Opus) and 0157 (Sonnet). Wave B after it: 0158, 0159, then 0161, then 0160.
Counts (keep current): returns per branch (sent back) 0; red series 0; deletion tasks from reviews 0; ratchet exceptions approved 0; merges with red CI 0. Merges since the last review (6e80c0b): 4 (review due after 1 more).

## Next

1. W4 (0116 lw-sense, alone), then Opus review, then 0152 batches and 0156 (Sonnet). Last review: 90983be..6e80c0b; count merges from 6e80c0b. L9 merged; CI green at 90983be (618 tests). L1 merged; CI green (614 tests). Review of 893adbd..f7b6fa5 done (tasks 0142-0145).
1d. 0161 (Sonnet, p1, small; after 0158 and 0159, before 0160): sync coordinator.md with WORKFLOW 4434921. 0158 now writes `docs/process/rules-map.md`, not a table in AGENTS.md.
1a. After W4 and its review (owner, 2026-12-02; Sonnet, p1): 0157 pattern ratchet in CI first; 0158 rule -> enforcement table and one `correct` pass may run in parallel (different files). Source: agent-workflows `topics/verification-pyramid.md`. 0157 moves to `ak ratchet` when `ak` runs in CI.
1b. Then 0159 (Sonnet, p1, small; needs 0157 and the merge of t3/audit-workflow-hardening): guard against lost work (`reset --hard`, `clean -f`, `checkout --`, `restore`, `stash drop`), Stop hook with `scripts/verify-fast.sh`, `Rejects:` line in briefs. Owner decision 2026-12-02 (agent-workflows SOURCES.md S1).
1c. Then 0160 (Sonnet, p2, small; after 0158 and 0159): audit of AGENTS.md, CLAUDE.md, coordinator.md and agent/skill descriptions - keep only what the code does not show, no emphasis words, ledger of every removed line, budget down. Owner decision 2026-12-02.
2. Next Opus review after 4-5 more merged branches (count from L1) after 4-5 merged branches (owner rule, 2026-11-30).
4. Workspace split W1-W11, then S1, logic L1-L9, R1, P1 release.
5. G8, G10, G11 only if cheap; they are p3.

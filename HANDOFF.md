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
- Hooks block only `.env` access, lab builds, Docker stop/rm, force push, push/merge/rebase from an agent worktree, `--no-verify`. Golden and baseline changes are checked by CI trailers.
- Model roles (owner, 2026-12-02, until 2027-01-02): `gemini-4-neon` (Antigravity, thought_level high) only for cross-model work (second-family review of risky merges or before a release, independent spec review, independent research). Never as a worker. Workers, normal reviewers, researchers: Claude, Sonnet by default, Opus where the brief says (docs/process/coordinator.md, rule 5).
- After a compaction read `.git/handoff-snapshot.md` (PreCompact hook). Merge with `--owns .git/briefs/<id>.md`.
- agent-kit (`ak` 0.1.0, phase 0): `.agent-kit.toml` sets `project.main_branch = "master"`; `ak doctor`
  is clean (5 ok, 1 info). On `ak` now: `ak doctor`, `ak project`, `ak config`. Still on repo scripts
  until agent-kit phase 1+: Bash and edit guards (`guard.sh`, `guard-edit.sh`; `ak guard` is not done),
  git hooks (`ak guard --git`), `merge.sh`, `tools/agent-metrics.py` (later `ak metrics`). Do not swap them early.
- 2026-11-30 coordinator tools (merge 8a82cbe, **not pushed yet**): `scripts/ci.sh --docker` waits for one
  of `CI_SLOTS` (2) build slots, so 3–4 agents may run; `merge.sh` prints only the CI result (log in a
  file), stops when a merge removes tests, and merges a series with one CI (`--no-ci` per branch, then
  `--finish`); `tools/check-scenarios.py` enforces INCIDENT-ATTRIBUTION §7 ↔ `aNN_` tests (FAILURE-SCENARIOS
  report-only, task 0151); briefs have `Stop when` / `Resume` lines (docs/process/coordinator.md).

## Running now

Nothing. Master 3ae227e pushed: W3 lw-core merged (classify, analyze, verdict, compare in
crates/lw-core; upward-import ast-grep rules removed, the compiler enforces it); CI green, 640 tests.
Owner to check: see the table in "Needs owner".
Counts: branches sent back 0; merges with red CI 0; subtraction items found by review (cumulative): 0 (the first review with a Subtraction section is the next one). Merges since the last review (6e80c0b): 4 (review due after 1 more).

## Needs owner

Table, not prose (docs/process/coordinator.md, rule 9). Reversible choices are not listed.

| Question | Options | Default if no answer | Effect of each |
|---|---|---|---|
| 0154: `LOCATED_SHARE_MIN` | 1/3 (now); other value | 1/3 | a higher value names the located layer less often (the headline stays `upstream_problem`); a lower value names it on thinner evidence |
| 0153: host-stall alert key | own key (now); shared key | own key | shared key lets a stall hold back an urgent outage alert |

## Next

1. W4 (0116 lw-sense, alone), then Opus review, then 0152 batches and 0156 (Sonnet). Last review: 90983be..6e80c0b; count merges from 6e80c0b. L9 merged; CI green at 90983be (618 tests). L1 merged; CI green (614 tests). Review of 893adbd..f7b6fa5 done (tasks 0142-0145).
2. Next Opus review after 4-5 more merged branches (count from L1) after 4-5 merged branches (owner rule, 2026-11-30).
4. Workspace split W1-W11, then S1, logic L1-L9, R1, P1 release.
5. G8, G10, G11 only if cheap; they are p3.

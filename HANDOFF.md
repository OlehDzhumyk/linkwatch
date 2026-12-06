# Handoff

Updated: 2026-12-06. The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

## State

1.0 lead, thread 4 of the road to 1.0. Local master equals origin/master.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Threads 1-3 merged 0315, 0243, 0265, 0300, C4 part 1, 0241, 0317, 0316, 0318 (RELEASE-1.0).
Thread 4 merged 0319 (one-path predicates, UK caveat constant, exact asserts), 0320 part a (deb
version script, no `lacks_link` wrapper), 0321 (test of the live one-path fact; review 2 must).
Architecture review 2 ran (`.git/handover/1-0-arch-review-2.md`, 7/10): merges since it: 1 of 4.
Done of 30 CODE criteria: R1, R2, R6, A11. In part: C1 (F5 0287 open), C4, A1. Section 0: no number
worse (tests 670 to 707; ignored 12; expect 8; size baselines 13 and 16; `ak status` 0 problems).
Counts: returns per branch 0300, 0317, 0318 twice each, compat once, thread 4 none; red series 0;
ratchet exceptions 0; deletion tasks from reviews 14 (27 items; 7 done).

## In flight

- None. No worker, no background command.
- Held, not merged: `t3/task-0316-f3` (owner row F3; same commit in reviewer branch
  `t3/review-0316-f3-restart-episode`); `t3/task-0320` (owner row gate script).
- Unmerged, for reading only: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`.

- Restart: a once scheduled task starts the next 1.0 thread (`/coordinate`, this file). The lead
  works itself; helpers only for dirty context, logs, search; gates stay. Second family:
  `delegate_task` antigravity `gemini-4-neon`, `isolation: worktree`.

## Next (ordered; RELEASE-1.0 ids)

1. 0324 (p1, verdict logic: a no-link span loses its carrier across a new run), then 0322 (one
   LiveVerdict type, split the outage counter), 0323 (small items). Second-family review each.
2. C3: 0237 (session format version) before C1 0287 (F5 depends on it), then 0308. C2: 0304, 0305.
3. A2 0293 (DOUBT D1), A3 0291, A10 0311, A8 0198, A9 0176, A5 0261 (now with the 0319 surface
   item), A7 0222, A6 0152; close 0172 (duplicate of 0236, A4); A1 fixture 0310.
4. C4 part 2: 0309 (API, session fields).
5. S1-S4 (0269, 0279, 0270, 0278) with `.git/handover/ui-critique-neon.md` (8 must; screens:
   `scripts/ui-demo.mjs`). 6. R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG 1.0 draft.
7. Last: Q3 (architecture- and quality-reviewer on `v0.13.0..HEAD`, second-family pass on verdict
   and web paths), Q4 (`/security-review`), Q2 (section 0), then the owner releases (O6).
8. ak migration (owner order, not 1.0): own scripts and hooks to `ak` (merge-agent, check-trailers,
   check-doc-paths, size-ratchet, agent-context-bytes, stop/precompact hooks, agent-metrics); keep
   verify-changed.sh, check-scenarios.py, ci.sh. One Sonnet worker; `.agent-kit.toml` and `.claude/`
   as `.git/handover/ak-migration-owner.patch`. 9. Not 1.0: `ak` chain 0167, 0162, 0169 then 0302
   (`ak` may read `t3/implement-task-0292-on-base`); `tools/check-*` as `ak check` gates.

Choices made for the owner in threads 1-4: `docs/handoff-history-2026-12.md` (end).

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| `lab` CI: hosts file has no `cpuset=` (lab has isolated CPUs 2,4) | set cpuset; leave | leave | `CI_HOST=lab` fails; only `sugarlap` and local Docker run CI |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0270: owner yes before code, or night rule "UI needs no approval" | ask; no approval | ask | decides who starts 0270 (S3) |
| 0129 vs 0238 (backlog audit: duplicate?) | keep both; close 0129 | keep both | closing 0129 delays histograms until 0237 |
| 0316 F3: close an offline episode at a new run? (live and `--reclassify` start over) | merge `t3/task-0316-f3`; keep one episode | keep one episode | merge: report agrees with live, but a tail after a fast restart can lose its observer cause (driver reset, suspend, own scan) and one outage counts twice; `.git/handover/0316-f3-review.md` |
| 0320 gate part: `scripts/core-tree-gate.sh` for ci.sh and ci.yml (same commands, reviewed) | allow (`--allow-config-change`); drop | drop | allow: one copy of the R6 gate; drop: two copies stay |
| GitHub may change `~` in a release asset name (`1.0.0~rc.1`) | try on the first candidate | try (O6) | `docs/ops/release.md` names the check |

Owner actions (cleanup of folders, containers, volumes, stash entries): history file, end.

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST=runner@sugarlap ak merge --finish` (pushes after green). `ak merge` needs a task id.
- `ak merge` flags test rewrites as removed tests or asserts; read the diff; a real rewrite takes
  `--test-change "<reason, max 200 chars>"`. Never use it for a lost check.
- `ak` brief: plain paths, comma separated, no backticks (`.git/briefs/<id>.ak.md`); name test files.
  Read-only agents and second-family reviewers need the diff in `.git/handover/`.
  Make it from `git diff --name-only master..<branch>` plus `tasks/**`: one missed file blocks the
  ownership gate (0317 lost a retry on `tick/overrun.rs`).
- `--finish --keep-worktree` (else it removes the lead's worktree); `ak merge` in the main checkout.
- The Mac cannot compile: Docker (`ak heavy run -- docker run ... deskd-dev-check`) or CI. `cargo deny`
  needs the network; a lost ssh after it: retry once, else `OFFLINE=1 scripts/ci.sh --docker`.
- One target volume for two worktrees: cargo trusts mtimes and kept an old `lw-model` (E0599).
  After a switch: `find crates src -name '*.rs' -exec touch {} +`, then `verify-changed.sh`.
- `ak merge` stops a changed ci.yml or ci.sh (owner only); keep gate edits in their own branch.
- No `--finish`, no commit while a worker runs. No hex hash here. Task `status`: todo/doing/blocked/done.

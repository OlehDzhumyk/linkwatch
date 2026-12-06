# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (1.0 lead, thread 3 of the road to 1.0). Local master equals origin/master.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Threads 1-2 merged 0315, 0243, 0265, 0300, C4 part 1, 0241, 0317 (states: RELEASE-1.0).
Thread 3 merged 0318 with 0316: one `classify::OutageEvidence` live and offline; a one-path layer
needs max(debounce, 3) ticks that are not our own; our own ticks never name a layer offline nor
move the live state (second-family review 2 rounds, 3 must fixed; CI green, pushed).
Done of 30 CODE criteria: R1, R2, R6, A11. In part: C1 (F5 0287 open), C4, A1. Section 0: no number
worse (tests 670 to 706; ignored 12; size baselines 13 and 16; `ak status` 0 problems).

## In flight

- None. No worker, no background command. The lead's worktree branch is merged.

## Restart in the new session

- A once scheduled task starts the next 1.0 thread with `/coordinate` and this file.
- The 1.0 lead works itself (owner); helpers only for dirty context, logs, search; gates stay.

## Next (ordered; RELEASE-1.0 ids)

1. Rest of the architecture review (`.git/handover/1-0-arch-review.md`; 0317, 0318 done): 0319
   (predicates, UK text, exact asserts), 0320 (subtraction). Merges since the last architecture
   review: 2 of 4. Task 0316 Follow-ups: F3 (offline episode across a new run within the merge
   gap; check goldens) and R2-5 (`isp_known` counts own ticks): small, verdict logic.
2. C1: 0287 (F5). C2: 0304, 0305.
3. A2 0293 (DOUBT D1), A3 0291, A10 0311, A8 0198, A9 0176, A5 0261, A7 0222, A6 0152; close
   0172 (duplicate of 0236, A4); A1 fixture 0310.
4. C3: 0237 then 0308 (session format version, frozen fixture). C4 part 2: 0309 (API, session fields).
5. S1-S4 (0269, 0279, 0270, 0278) with `.git/handover/ui-critique-neon.md` (8 must; screens:
   `scripts/ui-demo.mjs`). 6. R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG 1.0 draft.
7. Last: Q3 (architecture- and quality-reviewer on `v0.13.0..HEAD`, second-family pass on verdict
   and web paths), Q4 (`/security-review`), Q2 (section 0), then the owner releases (O6).
8. Not 1.0: `ak` chain 0167, 0162, 0169 (agent-kit) then task 0302; `tools/check-*` as `ak check` gates.

Choices made for the owner in threads 1-3: `docs/handoff-history-2026-12.md` (end).
## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| `lab` CI: hosts file has no `cpuset=` (lab has isolated CPUs 2,4) | set cpuset; leave | leave | `CI_HOST=lab` fails; only `sugarlap` and local Docker run CI |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0270: owner yes before code, or night rule "UI needs no approval" | ask; no approval | ask | decides who starts 0270 (S3) |
| 0129 vs 0238 (backlog audit: duplicate?) | keep both; close 0129 | keep both | closing 0129 delays histograms until 0237 |
| GitHub may change `~` in a release asset name (`1.0.0~rc.1`) | try on the first candidate | try (O6) | `docs/ops/release.md` names the check |

Owner actions (cleanup of folders, containers, volumes, stash entries): history file, end.

## Counts

- Returns per branch: 0300, 0317, 0318 twice each (review rounds 1, 2); compat once. Red series: 0.
- Ratchet exceptions: 0. Deletion tasks from reviews: 11 (20 items; 6 done).

## Pending

- `ak` may read branch `t3/implement-task-0292-on-base` (read-only) for agent-kit 0167, 0162.

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST=runner@sugarlap ak merge --finish` (pushes after green). `ak merge` needs a task id.
- `ak merge` flags test rewrites as removed tests or asserts; read the diff; a real rewrite takes
  `--test-change "<reason, max 200 chars>"`. Never use it for a lost check.
- `ak` brief: plain paths, comma separated, no backticks (`.git/briefs/<id>.ak.md`); name test files.
  Make it from `git diff --name-only master..<branch>` plus `tasks/**`: one missed file blocks the
  ownership gate (0317 lost a retry on `tick/overrun.rs`).
- `--finish` removes the worktrees of the merged branches, also the lead's own one: add
  `--keep-worktree`. The lead codes in its T3 worktree; `ak merge` runs in the main checkout.
- The Mac cannot compile: Docker (`ak heavy run -- docker run ... deskd-dev-check`) or CI. `cargo deny`
  needs the network; a lost ssh after it: retry once, else `OFFLINE=1 scripts/ci.sh --docker`.
- Perf numbers vary 15 % or more on the Docker VM: alternate two builds.
- Unmerged, for reading: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-brief-0300-on-base` (round-0 0300; merged work is in master).
- Do not run `--finish` while a worker runs, nor commit while it runs. Write no hex hash here (spelling).
- Task `status`: only todo, doing, blocked, done (`ak tasks check`, run by the stop hook).
- Read-only agents and second-family reviewers (git fails in their T3 worktree) need the diff in
  `.git/handover/`.

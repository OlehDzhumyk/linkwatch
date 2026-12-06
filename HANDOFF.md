# Handoff

The coordinator updates this file at the end of each session and reads it at the start.
Keep at most 80 lines. Full text up to 2026-12-06: `docs/handoff-history-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).
Public repository: write no personal data here.

## State

Updated: 2026-12-06 (1.0 lead, thread 2 of the road to 1.0). Local master equals origin/master.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Merged in this thread, CI green on runner@sugarlap: R6 core-tree gate (0315), release publish and
`.deb` (0243, 0265), one-path layer verdict (0300, second-family review: safe, confidence high),
compat snapshots of config keys and CLI (C4 part 1), perf A/B (0241, A11 done), RELEASE-1.0 states.
Thread 2 merged 0317 (one live one-path fact for alert, headline, advisor, `/api/status`, hero;
second-family review 2 rounds, all must/should fixed; CI green on runner@sugarlap).
Done of 30 CODE criteria: R1, R2, R6, A11. In part: C1, C4, A1 (A1 must 0317 closed). Section 0: no number worse
(tests 670 to 697; size baselines shrank in 4 functions and 2 files; all other numbers equal).

## In flight

- None. No worker, no background command.

## Restart in the new session

- A once scheduled task starts the next 1.0 thread with `/coordinate` and this file.
- The 1.0 lead works itself (owner: "do everything yourself; send helpers only for dirty context,
  logs or search"). Reviewers and auditors stay required gates.

## Next (ordered; RELEASE-1.0 ids)

1. Rest of the architecture review (`.git/handover/1-0-arch-review.md`; 0317 done): 0318 with 0316
   (one evidence counter; too few non-own ticks blame the provider), 0319 (predicates, UK text,
   exact asserts), 0320 (subtraction). Merges since the last architecture review: 1 of 4.
2. C1: 0287 (F5). C2: 0304, 0305.
3. A2 0293 (one weak-signal threshold; DOUBT D1), A3 0291, A10 0311, A8 0198, A9 0176, A5 0261,
   A7 0222, A6 0152; close 0172 as a duplicate of 0236 (A4); A1 fixture 0310.
4. C3: 0237 then 0308 (session format version, frozen fixture). C4 part 2: 0309 (API, session fields).
5. S1-S4 (0269, 0279, 0270, 0278) with the UI critique `.git/handover/ui-critique-neon.md`
   (8 must: F01-F08); `scripts/ui-demo.mjs` gives synthetic screens on the Mac.
6. R3 0312 and 0246, R4 0313, R5 0314 (ADR), R7 CHANGELOG 1.0 draft.
7. Last: Q3 (architecture-reviewer and quality-reviewer on `v0.13.0..HEAD`, second-family pass on
   verdict and web paths), Q4 (`/security-review`), Q2 (section 0 numbers), then the owner releases (O6).
8. Not 1.0: `ak` chain 0167, 0162, 0169 (agent-kit) then task 0302; `tools/check-*` as `ak check` gates.

Choices made for the owner in this thread (report): O1-O6 defaults apply (RELEASE-1.0 §6); 0283 and
0284 stay `blocked` with a "superseded by 0300" note (their boxes describe the rejected design);
`--test-change` waived two test rewrites in 0300 (same checks, table form; reasons in the merge);
0300 round-2 should became task 0316, its nit is in 0316; A11 accepted at +10 % load time.

## Needs owner
| Question | Options | Default | Effect |
|---|---|---|---|
| `lab` CI: hosts file has no `cpuset=` (lab has isolated CPUs 2,4) | set cpuset; leave | leave | `CI_HOST=lab` fails; only `sugarlap` and local Docker run CI |
| Local fixture expectations may be stale since 0249 | check; skip | check before a golden rewrite | skip: a rewrite may hide a defect |
| 0270: owner yes before code, or night rule "UI needs no approval" | ask; no approval | ask | decides who starts 0270 (S3) |
| 0129 vs 0238 (backlog audit: duplicate?) | keep both; close 0129 | keep both | closing 0129 delays histograms until 0237 |
| GitHub may change `~` in a release asset name (`1.0.0~rc.1`) | try on the first candidate | try (O6) | `docs/ops/release.md` names the check |

Owner actions: scratch folders, old containers and volumes, stash entries `t0292-gates`, `t0292-gates2`,
`t0292-gates3`: `docs/handoff-history-2026-12.md`. Pre-existing non-documentation IPs and MACs in
test fixtures (for example `compare_tests.rs`, `headline.rs`): a cleanup task is welcome.

## Counts

- Returns per branch: 0300 twice (review rounds 1 and 2), compat once (Sonnet review), 0317 twice
  (second-family rounds 1 and 2). Red series: 0.
- Ratchet exceptions: 0. Deletion tasks from reviews: 11 (20 items; 6 done: 0317 removed the advisor count and the hero advice fetch).

## Pending

- `ak` may read branch `t3/implement-task-0292-on-base` (read-only) for agent-kit 0167 and 0162.

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST=runner@sugarlap ak merge --finish` (pushes after green). `ak merge` needs a task id.
- `ak merge` flags test rewrites as removed tests or asserts; read the diff; a real rewrite takes
  `--test-change "<reason, max 200 chars>"`. Never use it for a lost check.
- `ak` brief: plain paths, comma separated, no backticks (`.git/briefs/<id>.ak.md`); name test files.
  Make it from `git diff --name-only master..<branch>` plus `tasks/**`: one missed file blocks the
  ownership gate (0317 lost a retry on `tick/overrun.rs`).
- `--finish` removes the worktrees of the merged branches, also the coordinator's own one.
- A worktree on a base older than 0307 still runs the old guard hook (blocks rebase): merge from
  the main checkout instead. Test a merge result first: `git merge-tree --write-tree`, `commit-tree`,
  a detached worktree, Docker.
- `cargo deny` needs the network; a lost ssh after it: retry once, else `OFFLINE=1 scripts/ci.sh --docker`.
- The Mac cannot compile the workspace: Docker (`ak heavy run -- docker run ... deskd-dev-check`) or CI.
- Perf numbers vary 15 % or more on the Docker VM: compare two builds in alternating rounds.
- Read-only agents have no shell: write the diff to `.git/handover/` and give them the path.
- Do not run `--finish` while a worker runs; do not commit while `--finish` runs.
- A short hex hash in HANDOFF prose can look like a word to the spelling check: write no hash there.
- Unmerged, left for reading: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-brief-0300-on-base` (the round-0 0300 branch; merged work is in master).

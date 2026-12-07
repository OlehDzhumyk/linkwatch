# Handoff

Updated: 2026-12-07 (thread 10). The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/process/history/handoff-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

## State

1.0 lead, thread 10 ended early (disk full). Local master equals origin/master; device CI green.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Thread 9: see history file. Mode (owner): coordinator plus waves of `delegate_task` workers
(claudeAgent, Opus), reviews by Opus and the second family; the lead does not code.
Architecture review 5: `.git/handover/1-0-arch-review-5.md` (8/10, no must). Merges since it: 3 of 4.
Done CODE criteria: R1, R2, R6, A11, C1, C2, C3, A3. In part: C4, A1.

## In flight

- Wave 3 stopped 2026-12-07: the Mac disk filled (Docker volumes, about 205 GB reclaimable).
  Workers cancelled, their containers stopped. Briefs `.git/briefs/<id>.md`, Base 9217f9c.
  Resume each: a new `delegate_task` (Opus, worktree) on its branch; the brief's `Resume:` applies.
  - `t3/implement-task-0339`: items 1-2 committed; next item 3.
  - `t3/implement-task-0337`: items 1-2 committed (no test run yet); next item 3.
  - `t3/implement-task-0293` (with 0131): all items committed; CI not run. Next: verify, then reviews.
- Held, not merged, by decision: `t3/task-0316-f3` (keep one episode; do not merge);
  `t3/task-0320` gate part (now the `core-tree` gate).
- Unmerged, read only: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
  `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
- Restart: a once scheduled task starts thread 11; it checks free disk first (`/coordinate`, this file).

## Next (ordered; RELEASE-1.0 ids)

1. Resume wave 3 (In flight): 0339 (observer rule: second family), 0337, 0293+0131 (A2;
   second family). Then the architecture review is due (after 1 more merge).
2. 0338 (architecture review 5 rest; f8, f9 are owner-only files: give a patch).
3. Check the local fixture expectations against the current code before any golden rewrite (owner).
4. 0326 continuous mode with retention (O3; ADR first; Opus). IPv6: 0228 with 0224, 0226, 0235
   (O2 b and O3 stand: keep the L tasks).
5. A10 0311, A8 0198, A9 0176, A5 0261, A7 0222, A6 0152; close 0172; A1 0310.
6. C4 part 2: 0309. S1-S4 (0269, 0279, 0270, 0278; 0270 needs no owner approval) with
   `.git/handover/ui-critique-neon.md`. R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG draft.
7. Arch review 4: 0329, 0330 (with review-3 should 4); review-3 nits; 0287 round-2 should.
8. Last: Q3, Q4, Q2; then prepare the release for the owner (O6: version, notes, rollback step).
9. Offer the owner a labelling tool task (label 2-3 real sessions; validates the analysis, D3).

## Owner decisions

2026-12-06: F3 lead decides (keep one episode). 0320 gate via ak. 0270 no approval. Local fixtures:
check. 0129 and 0238 keep both. O1 a; O2 b (IPv6 in 1.0); O3 continuous mode (0326); O4 a; O5 a
(replace chrono after 1.0); O6 the lead prepares, the owner releases.
2026-12-07: coordinator and wave mode; 0305 S-B option a (cause on HostAlert, done in 0334).

## Needs owner

| # | Question | Options | Default |
|---|----------|---------|---------|
| A4 | Free disk: remove old `lw-target-*` volumes of merged tasks (agent removal denied) | remove / keep | remove all but master, 1-0, clip, 0293, 0337, 0339 |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` as in tasks/0327 "Owner action" / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |

Owner actions: drop stash entry "lead-0323-wip-tag" (an agent drop was denied).

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief .git/briefs/<id>.ak.md --no-report "<reason>" --no-ci`,
  then `CI_HOST="$(sed -n 's/^CI_HOST=//p' .git/handover/ci-host.txt)" ak merge --finish --keep-worktree`.
- Review files: front matter (task, model, round, date, branch, head, status, outcome, fN lines);
  `ak review add` only validates them. A round-1 must stays open until `ak review verify --in <worktree>
  --model M --round 1 --by "<check>" <id> fN`; commit the review files on master before `ak merge`.
  A should in a merged round needs `-> NNNN` with the task id (a warning, not a stop). No round 3.
- `ak merge` flags renamed tests; a real rewrite takes `--test-change "<reason, max 200 chars>"`.
- Brief for ak: `Files you own:` from `git diff --name-only $(git merge-base master <b>) <b>`; add a
  file the branch got from master (it shows as outside the list).
- Worker briefs: `.git/briefs/<id>.md`; give `Base:`, owned files, Rejects, Plan depth, Stop when.
  Send findings with `t3_thread_send` to the worker thread; one message per round.
- The Mac cannot compile: Docker or CI. Mutants: one copy and its own target volume each.
- Owner-only files (`.agent-kit.toml`, `.claude/`, ci.sh, ci.yml): `git format-patch` in `.git/handover/`.
- After a merge that changes a local fixture in a worker tree: copy its JSON to the main checkout.
- No `--finish`, no commit while a worker runs. No hex hash here. Task `status`: todo/doing/blocked/done.

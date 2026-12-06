# Handoff

Updated: 2026-12-06. The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/process/history/handoff-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

## State

1.0 lead, thread 7 of the road to 1.0. Local master equals origin/master.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Threads 1-5: see history file. Thread 6 merged 0327 part 1. Thread 7 merged 0328 (one line view
`{v, seq}` and one `readable(v)` rule for every reader; `newer_lines` in two web endpoints;
review round 1 Opus in `reviews/`; device CI green, pushed).
Architecture review 4: `.git/handover/1-0-arch-review-4.md` (8/10, no must). Merges since it: 1 of 4.
Done CODE criteria: R1, R2, R6, A11, C1. In part: C3 (0237, 0328 done; 0308 open), C4, A1.

## In flight

- None. No worker, no background command.
- 0327 waits on the owner: patch `.git/handover/ak-migration-owner.patch` (3 commits: CI, hooks
  and gates use ak; delete the replaced scripts; review fixes). Part 2 is in the patch (commit B).
  Applies cleanly (thread 7 check). The classifier denies `git am` to agents: the owner applies.
- Held, not merged, by decision: `t3/task-0316-f3` (keep one episode; do not merge);
  `t3/task-0320` gate part (now the `core-tree` gate in the owner patch).
- Unmerged, read only: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-task-0292-on-base`, `t3/review-0316-f3-restart-episode`,
  `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
- Restart: a once scheduled task starts the next 1.0 thread (`/coordinate`, this file). The lead
  works itself; helpers only for dirty context, logs, search; gates stay. Second family:
  `delegate_task` antigravity `gemini-4-neon`, `isolation: worktree`.

## Next (ordered; RELEASE-1.0 ids)

1. After the owner applied the patch: check `ak check fast`, `ak check host`, one device CI; close
   0327 and 0302 (0302 also needs the `ci_remote_command` line, review f1). Do not wait for it.
2. C3: 0308 (follow its "Plan" section: generators with the v0.13.0 writer, upgrade fixture,
   mutation). C2: 0304, 0305.
3. Check the local fixture expectations against the current code before any golden rewrite (owner).
4. 0326 continuous mode with retention (O3; ADR first; Opus). IPv6: 0228 with 0224, 0226, 0235 (O2).
5. A2 0293, A3 0291, A10 0311, A8 0198, A9 0176, A5 0261, A7 0222, A6 0152; close 0172; A1 0310.
6. C4 part 2: 0309. S1-S4 (0269, 0279, 0270, 0278; 0270 needs no owner approval) with
   `.git/handover/ui-critique-neon.md`. R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG draft.
7. Arch review 4: 0329, 0330 (with review-3 should 4); review-3 nits and subtraction items;
   0287 round-2 should (`recover_session`).
8. Last: Q3, Q4, Q2; then prepare the release for the owner (O6: version, notes, rollback step).

## Owner decisions (2026-12-06)

F3: lead decides (keep one episode). 0320 gate: via ak. 0270: no approval. lab cpuset: leave.
Local fixtures: check. 0129 and 0238: keep both. `~` in asset name: try on the first candidate.
O1 a; O2 b (probe IPv6 in 1.0); O3 continuous mode (0326); O4 a; O5 a (replace chrono after
1.0); O6 the lead prepares, the owner releases.

## Needs owner

| # | Question | Options | Default |
|---|----------|---------|---------|
| A1 | Apply the ak migration patch (task 0327); agents cannot (classifier) | owner runs `git am .git/handover/ak-migration-owner.patch` on master / no | apply |
| A2 | Device CI runs the host gates (review 0327 f1, task 0302) | set `merge.ci_remote_command` as in tasks/0327 "Owner action" / no | set it |
| A3 | `ak` in GitHub CI (needs a token for the private agent-kit) | token / no | no |

Owner actions: drop stash entry "lead-0323-wip-tag" (an agent drop was denied).

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST="$(sed -n 's/^CI_HOST=//p' .git/handover/ci-host.txt)" ak merge --finish --keep-worktree`.
- The review gate needs a committed `reviews/` file (`ak review add`); a must moved with `-> <id>`
  needs that task file on master. `--no-review` for own work is refused by the classifier.
- `ak merge` flags test rewrites; a real rewrite takes `--test-change "<reason, max 200 chars>"`.
- `ak` brief: a line `Files you own: <plain paths, comma separated>` (`.git/briefs/<id>.ak.md`).
  Use `git diff --name-only master...<branch>` (three dots); reviewers get it in `.git/handover/`.
- The Mac cannot compile: Docker (`ak heavy run -- docker run ... deskd-dev-check`) or CI.
  After a branch switch: `find crates src -name '*.rs' -exec touch {} +`, then `verify-changed.sh`.
- Owner-only files (`.agent-kit.toml`, `.claude/`, ci.sh, ci.yml): test in a scratch clone and
  give a `git format-patch` in `.git/handover/`. No `sleep` in tests. lw-store own events: `write_own` (until 0329).
- The agent-kit thread runs full-access: log in `.git/ak-feedback.md`; the owner relays.
- ts-rs bindings in Docker: `cargo test -p linkwatch -p lw-web` (the root package turns on `ts`;
  `-p lw-web` alone does not compile the export tests).
- No `--finish`, no commit while a worker runs. No hex hash here. Task `status`: todo/doing/blocked/done.

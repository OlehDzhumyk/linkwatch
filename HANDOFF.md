# Handoff

Updated: 2026-12-06. The coordinator updates this file at the end of each session.
Keep at most 80 lines; no personal data (public repo). History: `docs/process/history/handoff-2026-12.md`.
Work items are task files: `ak tasks next`, `ak tasks list` (see `tasks/README.md`).

## State

1.0 lead, thread 5 of the road to 1.0. Local master equals origin/master.
Goal: linkwatch 1.0 as defined in `docs/RELEASE-1.0.md` (checklist, quality baseline, classes).
Threads 1-4: see history file. Thread 5 merged 0324 (no-link span keeps its carrier), 0322 (one
LiveVerdict type), 0323, 0237 (one session format rule; newer lines skipped and named), 0325
(architecture review 3 items), 0287 (a line keeps the time of its send; audit F5).
Architecture review 3: `.git/handover/1-0-arch-review-3.md` (8/10). Merges since it: 3 of 4.
Done CODE criteria: R1, R2, R6, A11, C1. In part: C3 (0237 done, 0308 open), C4, A1.

## In flight

- None. No worker, no background command.
- Held, not merged, by decision: `t3/task-0316-f3` (owner left F3 to the lead: keep one episode;
  do not merge); `t3/task-0320` gate part (to become an `ak check` gate, see Next 1).
- Unmerged, for reading only: `t3/718c924f`, `t3/implement-task-0247`, `t3/implement-task-0283`,
  `t3/implement-task-0292-on-base` (ak gates source); reviewer branches (owner may delete):
  `t3/review-0316-f3-restart-episode`, `t3/review-0322-verdict-refactor`, `t3/review-one-path-verdict-0323`.
- Restart: a once scheduled task starts the next 1.0 thread (`/coordinate`, this file). The lead
  works itself; helpers only for dirty context, logs, search; gates stay. Second family:
  `delegate_task` antigravity `gemini-4-neon`, `isolation: worktree`.

## Next (ordered; RELEASE-1.0 ids)

1. ak migration FIRST (owner, 2026-12-06: "we should have used ak long ago"). Replace
   verify-fast.sh, tools/check-trailers.py, check-doc-paths.py, size-ratchet.py, ratchetlib.py,
   agent-context-bytes.sh, agent-metrics.py (and their tests) with `ak trailers`, `ak docpaths`,
   a ratchet `type = "command"` rule, a byte-budget gate, `ak hook stop`/`precompact`, ccusage.
   Map: agent-kit message in thread "linkwatch night run wave 6" (19:28). The R6 core-tree gate of
   0320 becomes `[check.gates.core-tree]` run by `ak check`. Keep verify-changed.sh, check-scenarios.py.
   `.agent-kit.toml`, `.claude/`, ci.sh, ci.yml are owner-only: put that part in
   `.git/handover/ak-migration-owner.patch` (absent now) and name it in the end message.
2. C3: 0308 (frozen v0.13.0 session written by v0.13.0 code at tag v0.13.0, single-crate layout
   `src/store`; a session resumed across an upgrade; mutation: rename a field). C2: 0304, 0305.
3. Check the local fixture expectations against the current code before any golden rewrite (owner).
4. 0326 continuous mode with retention (O3; ADR first; Opus). IPv6: 0228 with 0224, 0226, 0235 (O2).
5. A2 0293, A3 0291, A10 0311, A8 0198, A9 0176, A5 0261, A7 0222, A6 0152; close 0172; A1 0310.
6. C4 part 2: 0309. S1-S4 (0269, 0279, 0270, 0278; 0270 needs no owner approval) with
   `.git/handover/ui-critique-neon.md`. R3 0312, 0246; R4 0313; R5 0314 (ADR); R7 CHANGELOG draft.
7. Arch-review-3 leftovers: should 4 (`== 1` vs MIN_COMPARABLE_PATHS), nits, subtraction items;
   0287 round-2 should: `recover_session` keeps `last_day` at an earlier day on reopen.
8. Last: Q3, Q4, Q2; then prepare the release for the owner (O6: version, notes, rollback step).

## Owner decisions (2026-12-06)

F3: lead decides (keep one episode). 0320 gate: via ak. 0270: no approval. lab cpuset: leave.
Local fixtures: check. 0129 and 0238: keep both. `~` in asset name: try on the first candidate.
O1 a; O2 "yes", read as b (probe IPv6 in 1.0), confirm with the owner; O3 continuous mode (0326);
O4 a; O5 a (replace chrono after 1.0); O6 the lead prepares, the owner releases.

## Needs owner

| Question | Options | Default | Effect |
|---|---|---|---|
| O2 reading: "yes" = IPv6 probing in 1.0 (0228, size L, plus 0224, 0226, 0235)? | b; a | b | b adds about 4 tasks before 1.0 |

Owner actions: drop stash entry "lead-0323-wip-tag" (an agent drop was denied); history file, end.

## Rules and traps

- Merge: `ak merge <branch> --task <id> --brief <plain brief> --no-report/--no-review "<reason>" --no-ci`,
  then `CI_HOST=runner@sugarlap ak merge --finish --keep-worktree` (pushes after green), main checkout.
- `ak merge` flags test rewrites; a real rewrite takes `--test-change "<reason, max 200 chars>"`.
- `ak` brief: plain paths, comma separated, no backticks (`.git/briefs/<id>.ak.md`), plus `tasks/**`.
  Use `git diff --name-only master...<branch>` (three dots); reviewers get it in `.git/handover/`.
- The Mac cannot compile: Docker (`ak heavy run -- docker run ... deskd-dev-check`) or CI.
  After a branch switch: `find crates src -name '*.rs' -exec touch {} +`, then `verify-changed.sh`.
- The stop hook runs a test-sleep ratchet: no `sleep` in tests; wait on channels. zsh: a glob in
  an assignment (`f=tasks/0237-*.md`) does not expand; use the real name.
- lw-store: the writer's own events take the stamp of the batch in work or of the periodic work;
  a new own event must use `write_own`, never `Queued::now` at write time.
- The agent-kit thread runs full-access: a linkwatch lead in auto mode cannot send to it; log in
  `.git/ak-feedback.md` and ask the owner to relay.
- No `--finish`, no commit while a worker runs. No hex hash here. Task `status`: todo/doing/blocked/done.

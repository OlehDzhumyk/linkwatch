# Working with agents

How the owner's session (the coordinator) runs implementation agents. Rules for the agents
themselves are in [AGENTS.md](../../AGENTS.md).

## Rules for the coordinator

1. One task = one agent = one worktree branch. The brief follows the template below.
2. At most two agents compile at the same time (Docker on the Mac has about 8 GB).
3. Do not give two parallel agents the same file. Name the files each one owns.
4. Merge one branch at a time into `master`; run `scripts/ci.sh --docker` after each merge,
   then push. CI on GitHub must be green before the next release.
5. After every 3–4 merged branches, and before every release, run the `architecture-reviewer`
   and `quality-reviewer` agents (Opus, `.claude/agents/`) on the range. Fix must-fix findings
   before new work.
6. A behaviour change goes in its own branch with its golden diff explained (ADR 0003); show the
   explanation to the owner before merging.
7. Deploy to lab from the GitHub release files, never by building on lab (ADR 0005).
8. If an agent stops (limit, crash), resume it in its own thread; its commits stay on its branch.
9. Start each session from `HANDOFF.md` and `tools/tasks.py next`. End each session by updating `HANDOFF.md`.
10. A commit that changes golden files or grows `tools/size-baseline.json` carries a `Golden-change:` or `Baseline-change:` trailer with the reason (`tools/check-trailers.py`, CI job `gates`). Your merge commit needs one only when the merge itself changes them.
11. After you merge a branch that changed golden output, copy its `testdata/golden/local-*/*.json` (gitignored) from the agent worktree into the main checkout before CI.

## Tools

- `/brief <id>...` (`.claude/skills/brief`): writes the brief below from task files.
- `/merge-agent <branch>` (`.claude/skills/merge-agent`, user-only): rules 4, 10, 11 in one
  script: merge, local golden copy, CI, push, worktree removal. It stops at the first failure.
- Agents `golden-diff-explainer` (rule 6, before a behaviour-change merge) and `privacy-auditor`
  (every branch, cheap) in `.claude/agents/`.
- `CHANGELOG.md` merges with `merge=union` (`.gitattributes`): no conflict, but check for a
  repeated `###` heading (the merge script warns).
- After every `git commit` or `git merge`, the hook `.claude/hooks/check-trailers.sh` runs the
  trailer gate on the branch, so a missing trailer shows at once.

## Brief template

```
Repository: linkwatch. Read AGENTS.md first, then <docs the task needs>.
Task <id>: <one sentence goal>. Kind: refactor (no golden change) | behaviour change.
Items (one commit each):
1. <what, where (files), done when (test or observable result)>
Files you own: <list>. Other agents work on: <list>; do not edit those.
Verify: TARGET_VOLUME=lw-target-<id> scripts/ci.sh --docker.
Report: commits, test counts, CI result, golden diff explanation, surfaces hit, what is left.
```

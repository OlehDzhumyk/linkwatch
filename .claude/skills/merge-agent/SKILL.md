---
name: merge-agent
description: Merge finished agent branches into master - merge --no-ff, copy local golden outputs, full Docker CI, push, remove the worktree. One branch, or a series with one CI. Use after agents report done.
disable-model-invocation: true
argument-hint: <branch> [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] | --finish [--no-push]
---

Merge the agent branch `$ARGUMENTS` (coordinator rules 4, 6, 10, 11 in
docs/process/coordinator.md).

Before the script:
1. Read the agent's report. If the branch changes golden files, show the owner the explanation
   of each diff entry and wait for a yes (rule 6).
2. Check that no other agent branch is merging now (one merge at a time).

Run, in the main checkout, as one foreground command (CI takes several minutes; timeout 600000):

```
sh .claude/skills/merge-agent/merge.sh $ARGUMENTS
```

Do not put a worktree path in the same command: guard.sh blocks a push next to a worktree path.

Series (2–4 branches done close together; CI is long, so run it once):
1. `sh .claude/skills/merge-agent/merge.sh <branch> --no-ci` for each branch, one at a time
   (same checks, golden copy and removed-test stop; no CI, no push, the worktree stays).
2. `sh .claude/skills/merge-agent/merge.sh --finish` (timeout 600000): one CI; green -> push and
   remove the merged worktrees; red -> it prints the bisect command. Revert only the bad merge
   (`git revert -m 1 <merge>`), send that task back, and run `--finish` again.

Before the script, compare `git diff --name-status master...<branch>` with the brief's "Files you
own". A file outside the list: do not merge; send the branch back. The script stops by itself
when the merge removes tests (`--allow-test-removal` only with the owner's yes). CI output goes
to a log file; the script prints its path and the result only.

If it stops:
- merge conflict: resolve it (keep both sides of CHANGELOG lines), commit, then run CI with
  `TARGET_VOLUME=lw-target-master scripts/ci.sh --docker`, push, and remove the worktree by hand.
- CI failed: read the failing gate. A golden test that fails only on `local-*` usually means
  the local outputs were not copied; otherwise fix on master or `git reset --merge ORIG_HEAD`.
- repeated CHANGELOG heading warning: join the two sections in a follow-up commit.

After it: update `HANDOFF.md` (State, Running now, Next) and count merged branches since the
last review. At 4 to 5, run the `architecture-reviewer` and `quality-reviewer` agents on the range.

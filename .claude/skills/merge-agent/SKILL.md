---
name: merge-agent
description: Merge one finished agent branch into master - merge --no-ff, copy local golden outputs, full Docker CI, push, remove the worktree. Use after an agent reports done.
disable-model-invocation: true
argument-hint: <branch> [--no-push] [--keep-worktree] [--allow-test-removal]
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

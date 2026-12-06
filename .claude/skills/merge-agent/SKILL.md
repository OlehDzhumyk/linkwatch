---
name: merge-agent
description: Merge finished agent branches into master, one branch or a series with one CI; use after agents report done.
disable-model-invocation: true
argument-hint: <branch> [--owns <brief file>] [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] [--allow-baseline-raise] [--allow-config-change] | --finish [--no-push]
---

Merge the agent branch `$ARGUMENTS` (coordinator rules 4, 6, 10, 11 in
docs/process/coordinator.md).

Before the script:
1. Read the agent's report. If the branch changes golden files, show the owner the explanation
   of each diff entry and wait for a yes (rule 6).
2. Check that no other agent branch is merging now (one merge at a time).
3. Find the brief file (`.git/briefs/<id>.md`, rule 4) and pass it with `--owns`.

Run, in the main checkout, as one foreground command (CI takes several minutes; timeout 600000):

```
sh .claude/skills/merge-agent/merge.sh $ARGUMENTS
```


Series (2–4 branches done close together; CI is long, so run it once):
1. `sh .claude/skills/merge-agent/merge.sh <branch> --no-ci` for each branch, one at a time
   (same checks, golden copy and removed-test stop; no CI, no push, the worktree stays).
2. `sh .claude/skills/merge-agent/merge.sh --finish` (timeout 600000): one CI; green -> push and
   remove the merged worktrees; red -> it prints the bisect command. Revert only the bad merge
   (`git revert -m 1 <merge>`), send that task back, and run `--finish` again.

Before the merge, the script stops by itself on a file outside the brief's "Files you own"
(with `--owns`; without it, read the printed file list yourself), when the branch removes
tests, changes no file, raises a ratchet baseline, or changes lint or compiler config (also
`[lints]` in a Cargo.toml). The gates are in `gates.py` (python3 3.11 or later). A rename
counts as a delete and an add; a file the gate cannot parse stops. A new key in a baseline
counts as a raise, so a pure move (`update --rekey`) also needs `--allow-baseline-raise`.
`--allow-test-removal`, `--allow-baseline-raise` and `--allow-config-change` only with the
owner's yes. Then nothing is merged: send the branch back.

If it stops:
- merge conflict: resolve it (keep both sides of CHANGELOG lines), commit, then run CI with
  `TARGET_VOLUME=lw-target-master scripts/ci.sh --docker`, push, and remove the worktree by hand.
- CI failed (single branch): the script already undid the merge.
  Read the failing gate and send the
  branch back, or fix master and merge again. In a series, `--finish` undoes nothing: bisect.
- repeated CHANGELOG heading warning: join the two sections in a follow-up commit.

After it: update `HANDOFF.md` (State, Running now, Next) and count merged branches since the
last review.

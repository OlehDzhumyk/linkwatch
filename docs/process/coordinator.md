# Working with agents

How the owner's session (the coordinator) runs implementation agents. Rules for the agents
themselves are in [AGENTS.md](../../AGENTS.md).

## Rules for the coordinator

1. One task = one agent = one worktree branch. The brief follows the template below.
   Plan depth follows the expected pain (owner rule, 2026-12-02). Write a spec first, and get
   the owner's yes, for: database and report formats, config keys, CLI flags, the golden output
   format, anything a user or a stored file depends on. Write no plan for an internal refactor
   (a task file and the brief are enough). In between: a short plan in the task file.
2. At most two agents compile at the same time (Docker on the Mac has about 8 GB):
   `scripts/ci.sh --docker` waits for a free build slot (`CI_SLOTS`, default 2). So three or
   four agents may work at once; the limit is how many branches the owner can read, not memory.
3. Do not give two parallel agents the same file. Name the files each one owns. A chain of tasks
   that depend on each other goes to one worker, in order, not to parallel workers.
4. Merge one branch at a time into `master`. When 2–4 agents finish close together, merge them
   as a series: each with `merge.sh <branch> --no-ci`, then one `merge.sh --finish` (one full CI,
   push, worktree removal). A red series is bisected per merge (`git bisect start --first-parent`)
   and only the bad merge is reverted and sent back. A single branch still gets `merge.sh <branch>`;
   red CI undoes that merge by itself. CI on GitHub must be green before the next release. Save
   each brief to `.git/briefs/<id>.md` (outside the tree) and pass it with `--owns`: before the
   merge, the script stops on a file outside "Files you own" or a removed test. Such a branch goes
   back, not a fix on master (tests that pass are not proof of a mergeable change).
5. After every 3–4 merged branches, and before every release, run the `architecture-reviewer`
   and `quality-reviewer` agents (Opus, `.claude/agents/`) on the range. Fix must-fix findings
   before new work. Reviewers are read-only (no `Bash`): save the git output they need
   (`git diff`, `git log --stat`, privacy-check output) to files and name the files in their brief.
   - Subtraction (owner rule, 2026-12-02): every `architecture-reviewer` report has a
     "Subtraction" section: workarounds that built up, code that rewrites what a dependency
     already gives, dead code. The coordinator turns each item into a task that DELETES (p2,
     Sonnet) and counts them (rule 9). A review with count 0 says so.
   - Each finding is `CONFIRMED` (reproduced) or `PLAUSIBLE`. The agent that fixes reproduces it
     first (a test or a command). Only the coordinator rejects a `CONFIRMED` finding, and only
     after running the agent's proof command itself; without proof the finding goes to a fix.
   - A re-check after a fix is a fresh reviewer (new diff plus the old findings), never the same
     agent continued. One model does it: the one that found the must-fix finding.
   - At most 2 review rounds per branch. A branch goes back only for a must-fix finding; a
     should-fix or nit finding goes to a follow-up task.
   - A large review report is a file, not text pasted by hand. This repository is public: run
     `sh tools/privacy-check.sh --staged` on the staged report, or keep the file under `.git/`.
   - Second model family (read-only, the same brief): a branch on a risky path (web input and
     auth, hooks and CI gates, the store format, exit codes, config) before its merge; a series
     that changed contracts between branches: one pass on the joint diff before the push. Name the
     model in `HANDOFF.md`; if it is not available, write "review pending: <model>" there and
     never swap the model silently.
   - Model roles (owner rule, 2026-12-02, for one month, until 2027-01-02; then the owner
     decides again). `gemini-4-neon` (Antigravity, `thought_level: high`) is only for
     cross-model work: the second-family review above (risky merges, before a release), an
     independent review of a spec, or research that needs an independent view. Never use neon or
     any Antigravity model as a worker. Workers, normal reviewers and researchers run on Claude:
     Sonnet by default, Opus where the brief says.
6. A behaviour change goes in its own branch with its golden diff explained (ADR 0003); show the
   explanation to the owner before merging.
7. Deploy to lab from the GitHub release files, never by building on lab (ADR 0005). Never
   deploy without the owner watching. The planned `scripts/deploy.sh <host>` uses its own deploy
   key, restricted on the host (`restrict,command="..."` in `authorized_keys`), through
   `ssh -F /dev/null -o IdentityAgent=none -o IdentitiesOnly=yes -i <deploy key>`; never the
   owner's agent or `~/.ssh/config`.
8. If an agent stops (usage limit, crash), the coordinator restarts it from its branch: a new
   agent in the same worktree with the same brief. T3 does not resume subagents. The brief's
   `Resume:` line makes it continue from the first item without a commit. A worker that has no
   commit loses its worktree when a limit kills it, so the brief asks for a WIP commit early.
9. Decisions that wait for the owner go in `HANDOFF.md` "Needs owner" as a table, not prose:
   `question | options | default (what happens if the owner does not answer) | effect of each`.
   A reversible choice is not listed: pick the default, say which, and proceed.
   Start each session from `HANDOFF.md` and `tools/tasks.py next`. End each session by updating `HANDOFF.md`.
   Before a compaction the `PreCompact` hook writes a git snapshot to `.git/handoff-snapshot.md`;
   read it after a compaction. Unattended runs (night): stop after the planned number of waves,
   or when `python3 tools/agent-metrics.py --since <start>` shows more tokens than the budget,
   or when the same series is red twice, or the queue needs the owner. The agent cannot see
   `/usage-limits`; the owner checks it before leaving.
   Keep `HANDOFF.md` "Counts" current. These four numbers, no others: returns per branch (sent
   back), red series, deletion tasks from reviews (items and tasks done), ratchet exceptions
   approved. If returns or red series grow, the briefs or the task size are wrong.
10. A commit that changes golden files or grows `tools/size-baseline.json` or `tools/pattern-baseline.json` carries a `Golden-change:` or `Baseline-change:` trailer with the reason (`tools/check-trailers.py`, CI job `gates`). Your merge commit needs one only when the merge itself changes them.
11. After you merge a branch that changed golden output, copy its `testdata/golden/local-*/*.json` (gitignored) from the agent worktree into the main checkout before CI.
12. Freeze (owner rule, 2026-12-02): no new process mechanism (hook, gate, skill, or script for
    the workflow) until 2026-12-16. Then the owner measures. The queue 0157-0160 was decided
    before the freeze. A task that adds a mechanism waits in `HANDOFF.md` "Needs owner".

## Tools

- `/brief <id>...` (`.claude/skills/brief`): writes the brief below from task files.
- `/merge-agent <branch>` (`.claude/skills/merge-agent`, user-only): rules 4, 10, 11 in one
  script: ownership (`--owns`) and removed-test stop before the merge, merge, local golden copy,
  CI (log to a file, only the result is printed; red undoes the merge), push, worktree removal.
  It stops at the first failure. Series: `--no-ci` per branch, then `--finish` once.
  Tests: `.claude/skills/merge-agent/merge.test.sh` (CI).
- `tools/check-scenarios.py` (CI): every row of an enforced scenario table has a test named after
  its id (`fn a07_…` for INCIDENT-ATTRIBUTION §7) and back. FAILURE-SCENARIOS is report-only
  until its tests carry `fs_<id>_` names (task 0151).
- `tools/pattern-ratchet.py` (CI): no new prod `.unwrap()`, test sleep, `#[allow(`, or `unsafe`;
  the message names the fix. After a move of files: `update --rekey`. Exception on a line:
  `ratchet-allow(<rule>): <reason> until YYYY-MM-DD`. Raising the baseline needs `Baseline-change:`.
- `.worktreeinclude`: `claude -w` and subagent worktrees get `testdata/golden/local-*` copied.
  T3 worktrees may not read this file: keep the `Setup: cp -R ...` line in briefs.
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
Base: <commit the worktree must start from>. Check it first: `git merge-base --is-ancestor <Base> HEAD`;
if it fails and you have no commits yet, `git switch -c <branch>-on-base <Base>` and work there;
with commits, stop and report (no rebase, no merge).
Items (one commit each):
1. <what, where (files), done when (test or observable result)>
Files you own: `<path or glob>`, `<path or glob>` (each in backticks: merge.sh --owns reads them).
Other agents work on: <list>; do not edit those.
Verify: TARGET_VOLUME=lw-target-<id> scripts/ci.sh --docker.
Rejects: <one pass/fail check that FAILS on the most plausible wrong implementation>; required
for a behaviour change (for a refactor: "no golden file changes").
Stop when: all items are committed and CI is green. Also stop and report when the same check
fails 3 times, an item needs a file you do not own, or an item needs a decision the brief lacks.
WIP: make the first WIP commit within about 10 minutes, then one commit per item (rule 8 says why).
Resume: if you start in a worktree that has commits, run `git log --oneline <Base>..HEAD` and
`git status`, commit or stash what is left, and continue from the first item without a commit.
Report: commits, test counts, CI result, the output of the Rejects check, golden diff
explanation, surfaces hit, what is left.
```

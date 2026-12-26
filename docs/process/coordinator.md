# Working with agents

How the owner's session (the coordinator) runs implementation agents. Rules for the agents
themselves are in [AGENTS.md](../../AGENTS.md).

## Rules for the coordinator

1. One task = one agent = one worktree branch. One brief has one behaviour change. The brief follows the template below.
   Plan depth follows the expected pain. Write a spec first, and get
   the owner's yes, for: database and report formats, config keys, CLI flags, the golden output
   format, anything a user or a stored file depends on. Write no plan for an internal refactor
   (a task file and the brief are enough). In between: a short plan in the task file.
2. At most TWO agents write code at a time (owner 2026-12-25), never in the same files; read-only reviewers and readers may run beside it.
   Builds and tests run on a CI host, not in local Docker. Local Docker only for the local golden
   fixtures, in the one volume `lw-target-local`; `ak heavy` (`heavy.slots`, default 2) serializes it.
3. Do not give two parallel agents the same file. Name the files each one owns. A chain of tasks
   that depend on each other goes to one worker, in order, not to parallel workers.
4. Tests in three levels (owner 2026-12-24). A worker checks only the changed crates and their dependents: `sh scripts/verify-changed.sh --plan` names them; clippy and nextest run on a CI host with `ak heavy run --remote`. The coordinator merges with `--no-ci` and does not push. One `ak merge --finish` with `FULL=1` at the end of the day, or after 5 merges, then the push. Full CI at once for: stored formats, `Cargo.lock`, CI and packaging files, code of one platform, and before a release.
   Merge one branch at a time into `master`. When 2–4 agents finish close together, merge them
   as a series: each with `ak merge <branch> --task <id> --brief <file> --no-ci`, then one
   `ak merge --finish` (one full CI, push, worktree removal). A red series is bisected per merge
   (`git bisect start --first-parent`) and only the bad merge is reverted and sent back. CI on GitHub must be green before the next release. Save
   each brief to `.git/briefs/<id>.md` (outside the tree) and pass it with `--brief`: before the
   merge, `ak merge` stops on a file outside "Files you own", a removed test, an empty branch, a
   raised ratchet baseline, or changed lint or compiler config (also `[lints]` in a Cargo.toml).
   An `--allow-*` flag only with the owner's yes. Such a branch goes back, not a fix on master (tests that pass are not proof of a mergeable change).
5. **Who reviews a branch** (owner 2026-12-26): a read-only Opus 5.6 reviewer, all rounds. `gemini-4-neon` does not review single branches.
   At the end of a wave: ONE neon review of the joint diff of the risky paths (web access and sign-in, privacy and redaction, stored data and
   retention, config, release scripts), from the last commit that neon reviewed (`HANDOFF.md`, "Pending") to the last merge. No risky change: no run.
   Exception: a contract or a stored format on which the next task builds: neon reviews that branch before the next task starts.
   A `CONFIRMED` must of neon after the merge is a task, and it blocks the next release. Neon finishes before a release. No quota: one
   "Pending" line with the base commit; no Opus run in its place. If the `ak merge` gate asks for a second family: `ak review pending`.
   After every 4–5 merged branches, and before every release, run the `architecture-reviewer`
   and `quality-reviewer` agents (Opus, `.claude/agents/`) on the range. Fix must-fix findings
   before new work. Reviewers are read-only (no `Bash`): save the git output they need
   (`git diff`, `git log --stat`, `ak privacy` output) to files and name the files in their brief.
   - Subtraction: every `architecture-reviewer` report has a
     "Subtraction" section: workarounds that built up, code that rewrites what a dependency
     already gives, dead code. The coordinator turns each item into a task that deletes (p2). A review with no item says so.
   - Each finding is `CONFIRMED` (reproduced) or `PLAUSIBLE`. The agent that fixes reproduces it
     first (a test or a command). Only the coordinator rejects a `CONFIRMED` finding, and only
     after running the agent's proof command itself; without proof the finding goes to a fix.
   - A re-check after a fix is a fresh reviewer (new diff plus the old findings), never the same
     agent continued. One model does it: the one that found the must-fix finding.
   - Review rounds per branch (owner 2026-12-23): at most 2 for a normal task, at most 3 for a task on a
     risky path (rule 13). A must-fix finding that is open after the last round: a new brief or a new
     approach, no extra round. A branch goes back only for a must-fix finding; a should-fix or nit
     finding goes to a follow-up task.
   - A large review report is a file, not text pasted by hand. This repository is public: run
     `ak privacy --staged` on the staged report, or keep the file under `.git/`.
   - Model roles (owner rule, until 2027-01-02; then the owner
     decides again). `gemini-4-neon` (Antigravity, `thought_level: high`) is only for
     cross-model work: the second-family review above (end of a wave, before a release), an
     independent review of a spec, or research that needs an independent view. Never use neon or
     any Antigravity model as a worker. Workers run on Opus 5.6 (owner 2026-12-22). Each `delegate_task` has `target.options.effort: "medium"`,
     unless the brief names another level (owner 2026-12-24). Branch reviews: Opus (first line of this rule).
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
   Start each session from `HANDOFF.md` and `ak tasks next`. End each session by updating `HANDOFF.md`.
   At each wave end also read the canon `CHANGES.md` rows newer than [canon.md](canon.md); port or record each.
   Start a new coordinator session from HANDOFF.md after a merge series; keep context under 200k (the hook
   `coordinator-context.py` warns; trial, owner 2026-12-24). HANDOFF.md: at most 80 lines and 6000 bytes, one rewrite at the end of a wave, and one when the hook gives the context warning.
   Before a compaction the `PreCompact` hook (`ak hook precompact`) writes a git snapshot to
   `.git/agent-kit/state/handoff-snapshot-<time>.md`;
   read it after a compaction. Unattended runs (night): stop after the planned number of waves,
   or when ccusage (pinned; agent-kit recipes, section 3) shows more tokens than the budget,
   or when the same series is red twice, or the queue needs the owner. The agent cannot see
   `/usage-limits`; the owner checks it before leaving.
   No hand counters in `HANDOFF.md`: numbers come from scripts and files (review files, git, rule 14).
   At the end of each wave, follow `.claude/skills/reflect/SKILL.md`, rewrite `HANDOFF.md` and run
   `ak handoff check` in the main checkout. Fix each FAIL line
   before the wave ends; give each WARN line to the owner.
   If returns or red series grow, the briefs or the task size are wrong.
10. Trailers `Golden-change:` and `Baseline-change:`: row H3a of [rules-map.md](rules-map.md). `ak trailers` names the fix.
11. After you merge a branch that changed golden output, copy its `testdata/golden/local-*/*.json` (gitignored) from the agent worktree into the main checkout before CI.
12. No process freeze (owner, 2026-12-06). Measure a new mechanism as you go: task returns and
    owner rewrites (rule 14).
13. Workers run in auto mode (owner, 2026-12-02; agent-workflows WORKFLOW section 7, rule 6):
    `delegate_task` with provider `claudeAgent`, `runtimeMode: "auto"`, `isolation: "worktree"`.
    A worker report names each false stop (the mode blocked a safe action) on a `false stop:`
    line. More than 1 per 10 tasks in the reports: report it to the owner. UI task: Opus makes the mockup, the owner approves it (docs/design/).
14. Fewer round-1 findings (owner via agent-workflows, 2026-12-07). Most round-1 musts checked
    product rules that the brief did not name.
    - Take `Invariants:` and `Hard cases:` from the reviewer prompts and the last reviews of the
      area. Paste the same two lines into the reviewer brief; its Lead note starts "Invariants given."
    - A brief has about 25 lines, not counting "Files you own". Each line has a report field or
      the `ak merge` gate, or it goes; the Read, Other agents, WIP, Resume and Setup lines stay (rule 8, Tools).
      Link files; do not copy them. A new line replaces a line, or moves one into a test or gate.
    - A SELF-REVIEW "no" goes into `NOT DONE:`, so the report gate blocks the merge. A row `I1: not checked (<reason>)`
      stays out of `NOT DONE:`; the coordinator reads the reason before the merge.
    - A must of the same kind that comes back becomes a deterministic test or gate (example: the
      LAYER_CODES test of 0323); then its brief text goes.
    - Before a series of tasks in one area, an Opus reviewer with the architecture-reviewer brief
      reads the design or state table (input: the task file), before the first worker starts.
    - Measure from the review files, no typed count: a branch "has a round-1 must" if any of its
      `-r1.md` files has a `fN: must` line; a second round is any `-r2.md` file. Baseline (19
      branches, 2026-12-06/07): 13 had a round-1 must, 8 had a second round. After about 10 new
      branches, report before and after to the owner.

## Tools

- Tool feedback: when a merge, review or task command blocks for a tool reason or needs a hand fix (conflict, edited brief,
  rewritten report), add one line to `.git/ak-feedback.md` at once, before the next merge.
- `sh scripts/verify-changed.sh` (task 0272): clippy `-D warnings` and the tests of the crates changed
  against the base and of every crate that depends on them, in Docker; also uncommitted files.
  `--plan` shows the selection without Docker. A path it does not know checks the whole workspace.
  Clippy runs with and without default features, each with and without `--all-targets`. It does not
  check each extension feature alone.
  A worker runs it before the report, not in a Stop hook: the hook has a limit of 120 s, and a run
  can wait for an `ak heavy` slot. It does not replace the full CI of a series. Tests: `scripts/verify-changed.test.sh`.
  Each worktree has its own build folder in the volume (task 0360): about 4 GB for 5 crates, and
  its first run builds everything. A run removes the folders of removed worktrees.
- `ak merge` (agent-kit): rules 4 and 10 (task 0327 replaced the merge-agent skill). Rule 11 is by hand.
  Before a series: `ak merge --plan --build <b1> <b2> ...` (order, conflicts and one build of the merged plan in a temp worktree; on the device CI with `merge.ci_host = "auto"`; no ref changes). Then `ak merge <b> --no-ci` in that order and `ak merge --finish` once.
  A conflict: `ak merge` undoes it. Resolve it in the branch worktree `<W>`: `git -C <W> merge --no-ff --no-commit master`,
  resolve, `git -C <W> commit --cleanup=strip --no-edit`, the checks of rule 4 on the new head, then a new review round or
  `ak merge <b> --merge-resolution "<reason>"`. Never finish a merge by hand in the main checkout.
  A must finding closes only by `ak review verify` (a test that fails without the fix), not by a reviewer note.
  The gate reads review files committed on master only, `outcome` one of `sent-back`, `merged`, `open`. Copy the reviewer's file to master and `git rm` it on the branch before any other branch commit (the merge subject is the branch tip subject).
- `ak ui for <paths>` (task 0855): a brief whose `Files you own:` touch `src/web/ui/src/**` or `crates/lw-web/src/**` quotes its rows of `docs/ui/` as `Invariants:`; `[has a test]` proves only that the name exists.
- `.worktreeinclude`: `claude -w` and subagent worktrees get `testdata/golden/local-*` copied.
  T3 worktrees may not read this file: keep the `Setup: cp -R ...` line in briefs.

## Brief template

Rule 14 limits this brief. Goal and `Rejects:` come first; `Stop when` and `Report` come last.
`ak merge --brief` reads the `Files you own:` line: backticked paths only, nothing else on it.

```
Task <id>: <one sentence goal>. Kind: refactor (no golden change) | behaviour change | design (no code).
Rejects: <one pass/fail check that fails on the most plausible wrong implementation>; required
for a behaviour change (for a refactor: "no golden file changes").
Invariants (the reviewer gets the same questions):
I1: <yes/no question, one for each row, 2-4 rows: only product rules this change can break>
Hard cases (state logic: a state table, one row per case, before code):
H1: <one sequence for each row that reviewers broke before in this area>
Read: AGENTS.md, tasks/<id>-*.md, <docs the task needs>. Setup: <cp line of the brief skill>.
Base: <commit>. Check: `git merge-base --is-ancestor <commit> HEAD`; if it fails and you have no
commits, `git switch -c <branch>-on-base <commit>`; with commits, stop and report.
Context (a feature only; owner 2026-12-22), one line each: calibration of the signal; Linux, macOS, Windows;
  a second device; cable, Wi-Fi or both; no data; what changed after the calibration; load and privacy.
  No web UI work before the features end: only types and strings that a gate needs.
Items (one commit each):
1. <what, where (files), done when (test or observable result)>
Files you own: `<path or glob>`, `<path or glob>` (with the follow-on files: brief skill step 3)
Other agents work on: <list>; do not edit those.
Verify: AGENTS.md "Verifying" (changed crates and dependents on a CI host; no full CI, or the reason of rule 4);
for a verdict, analysis or session rule also TARGET_VOLUME=lw-target-local sh scripts/verify-changed.sh.
WIP: the first WIP commit within about 10 minutes (rule 8). Temporary files: your own folder from `mktemp -d`; agents share `$TMPDIR`. Resume: with commits, read
`git log --oneline <commit>..HEAD` and `git status`, commit what is left, continue from the first open item.
Set status: done in the task file (design: doing). Commit; do not push or merge.
Stop when: all items are committed and the checks are green; or the same check fails 3 times, or an
item needs a file you do not own or a decision the brief lacks.
Report (`STATUS:` and `NOT DONE:` each on its own line): `STATUS: done (...)` or blocked, commits, Base check, result of each check, Rejects output, golden diff,
surfaces hit, `false stop:` (none, or each blocked safe action), `SELF-REVIEW:` one row for each id, no table: `I1: yes, <test or file:line>`,
`I1: no` or `I1: not checked (<reason>)` ("yes" without evidence = "not checked"), then `NOT DONE:` (none, or each "no").
```

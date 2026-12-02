---
id: 0161
title: Q5: sync docs/process/coordinator.md with agent-workflows WORKFLOW (4434921)
status: done
priority: p1
size: s
depends: 0158, 0159
branch: t3/coordinator-workflow-sync-0161
---

## Why

Owner decision (2026-12-02), after a `gemini-4-neon` review of WORKFLOW. The coordinator rules
of linkwatch must match the shared workflow. Text only: no new mechanism, no code. Model: Sonnet.
It runs after 0158 and 0159 and before 0160 (same files: `coordinator.md`, `/brief`). Some of
these rules may already be in `coordinator.md` (the hardening branch added several): read it
first, add only what is missing, and list in the report which item was already there.

## What

Edit `docs/process/coordinator.md` (and the `/brief` skill, the brief template and the review
agents only where an item says so). Each item is one commit. Source of truth: the text of
`~/Developer/agent-workflows/WORKFLOW.md` (commit 4434921); where it and this list differ, stop
and report.

1. **WIP commit:** a worker makes its first WIP commit within about 10 minutes (the brief
   template says so; the `Resume:` line depends on commits).
2. **Usage limit:** a worker killed by a usage limit is restarted by the coordinator from its
   branch (same worktree, same brief; T3 does not resume subagents). Rule 8 is updated.
3. **Dependent chains:** a chain of tasks that depend on each other (W5...W11 if they do) goes
   to one worker, in order, not to parallel workers. Add to rule 3.
4. **Review:** the Opus review every 4-5 merges has a "Subtraction" section; at most 2 review
   rounds per branch, the re-check by one model (fresh reviewer, as now); large review reports
   are files: for this public repository run `sh tools/privacy-check.sh` on them, or keep them
   under `.git/`.
5. **Plan depth** by expected pain; **owner decisions** as option tables in HANDOFF "Needs
   owner" (question, options, default, effect).
6. **Second family:** `gemini-4-neon`, `thought_level: high`, only for risky merges or before a
   release (or a spec review, independent research); a "review pending: <model>" line in
   HANDOFF when it is unavailable; never a silent substitute; never a worker.
7. **Freeze (until 2026-12-16):** no new process mechanisms (hooks, gates, skills, scripts for
   the workflow) until 2026-12-16; then the owner measures. The queue 0157-0160 was decided
   before the freeze. Write the date in the file.
8. **HANDOFF Counts** stays current; the rule says which numbers: returns per branch (sent
   back), red series, deletion tasks from reviews, ratchet exceptions approved. Do not add
   other counts.

9. **Scenario gate text (found by 0158):** `coordinator.md` "Tools" says `tools/check-scenarios.py`
   runs in "(CI)", but it runs only in `scripts/ci.sh` (lines 160-163), not in
   `.github/workflows/ci.yml`. Make text and files agree: add the two commands to the `gates`
   job in `ci.yml` (same two lines as in `scripts/ci.sh`; this is parity, not a new mechanism).
   Own `.github/workflows/ci.yml` for this item only.
10. **Rule map:** `docs/process/rules-map.md` (0158) names rule numbers of `coordinator.md`.
    After the edits above, every row still points to the right rule.

## Done when

- [x] Each item above is in `coordinator.md` exactly once (`grep` per item shown in the report); none contradicts another rule.
- [x] `docs/process/rules-map.md` (from 0158) still matches the rule numbers; if a rule moved, the map is fixed.
- [x] No mechanism was added: `git diff --stat` touches only the files owned below.
- [x] `tools/agent-context-bytes.sh` is not above the budget.

## How to check

`TARGET_VOLUME=lw-target-0161 scripts/ci.sh --docker` passes. No golden change, no code change.
Rejects: a rule from the list that is missing from `coordinator.md`, or present twice.
Files you own: `docs/process/coordinator.md`, `docs/process/rules-map.md`,
`.claude/skills/brief/SKILL.md`, `.claude/agents/architecture-reviewer.md`, `HANDOFF.md`
(Counts line only), `.github/workflows/ci.yml` (item 9 only), `CHANGELOG.md`.

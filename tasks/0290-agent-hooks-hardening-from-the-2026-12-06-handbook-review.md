---
id: 0290
title: Agent hooks and reviews: apply the 2026-12-06 handbook findings
status: done
priority: p2
size: s
depends:
branch:
---

## Why

The agent-workflows coordinator sent this on 2026-12-06 during the night run, "on the owner's
request". It came from an agent, not from the owner directly: report it in the morning report.
Details with file:line and proof: `reviews/2026-12-06-handbook-apply.md`, section 4, in the
agent-workflows project (checked at f81a5ad; recheck on master).
Risk path (hooks, gates): second-family review before the merge.

## Done when

- [x] `.claude/hooks/stop-verify.sh` blocks with `{"decision":"block","reason":...}` on stdout and exit 0; keep MAX_BLOCKS, `stop_hook_active` and fail-open rules. `guard.test.sh` has a case with "No such file or directory" in a red log that fails on the old hook.
      Evidence (2026-12-13): superseded: stop-verify.sh is gone; the Stop hook is `ak hook stop` (.claude/hooks/guard.test.sh header, ea09c1c3).
- [x] Brief skill and report: a bug or behaviour change starts with a test that fails on Base, committed with its red output; report field "RED FIRST:"; check output comes from the final HEAD.
      Evidence (2026-12-13): .claude/skills/brief/SKILL.md:38-39 (`Red-first:`, report field `RED:`) and rule 14 (a3a2fa65); .claude/agents/worker.md step 5 (check on the final commit).
- [x] Branch review question: is the expected value of a new test computed by the code under test, or copied from its output?
      Evidence (2026-12-13): .claude/agents/branch-reviewer.md:29 (question 7).
- [x] `effort: high` in the two Opus reviewer agent files; `effort: medium` in `golden-diff-explainer.md`.
      Evidence (2026-12-13): not done (architecture-reviewer.md and quality-reviewer.md have no `effort`; golden-diff-explainer.md has none): moved to task 0516 (C1).
- [x] Owned files: .claude/hooks/**, .claude/skills/brief/**, .claude/agents/**, CHANGELOG.md, tasks/0290-*.md
      Evidence (2026-12-13): a file list, not a check.

Not in this task, owner decides: `"onFailure": "block"` on the two PreToolUse hooks in
`.claude/settings.json` (needs Claude Code 2.1.295+; a wrong effect would block every tool call of
an unattended run).

## How to check

`sh .claude/hooks/guard.test.sh && sh .claude/skills/merge-agent/merge.test.sh`

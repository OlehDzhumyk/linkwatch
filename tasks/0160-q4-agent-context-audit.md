---
id: 0160
title: Q4: audit of agent context files - keep only what an agent cannot see in the code
status: done
priority: p2
size: s
depends: 0158, 0159, 0161
branch: t3/agent-context-audit
---

## Why

Owner decision (2026-12-02), from the Anthropic talk "Lydia Hallie" (agent-workflows
`SOURCES.md` S1): a context file keeps only what an agent cannot see in the code: commands,
boundaries, non-obvious constraints, privacy rules. Everything else costs tokens in every
session and ages. Model: Sonnet. It runs after 0158, 0159 and 0161 because they edit `AGENTS.md`,
`docs/process/coordinator.md` and the `/brief` skill; this task must start from their result.

## What

Audit: `AGENTS.md`, `CLAUDE.md`, `docs/process/coordinator.md`, `docs/process/rules-map.md`
(from 0158), `.claude/agents/*.md` (the `description:` lines and bodies) and
`.claude/skills/*/SKILL.md` (same).

1. **Keep** a line only if it passes one test: an agent cannot learn it from the code, the
   tests, a lint message or `--help`. Allowed classes: a command to run, a boundary (who may
   import whom, files an agent may not touch), a constraint that is not obvious, a privacy or
   secret rule.
2. **Remove** a line that restates code (a layer list the compiler already enforces after W3, a
   struct field list, what a function does), repeats another line, describes history, or states
   a rule that a gate now enforces with a message that names the fix (see the table of 0158:
   the rule stays in the table, not in prose).
3. **Emphasis words:** remove shouting (capitals, `IMPORTANT`, `CRITICAL`, `MUST`, `NEVER!`,
   bold used as alarm, exclamation marks). The constraint stays, said once, in plain words and
   with its reason. A plain lower-case "never" in a privacy or secret rule stays: it is the
   constraint itself (`AGENTS.md` "Ways to hurt yourself" 1 and 6).
4. **Agent and skill descriptions:** each `description:` says when to use the agent or skill in
   one sentence, in the form the loader needs; cut anything else. Do not change `name`, `tools`
   or `model`.
5. **Ledger:** commit a table `docs/process/context-audit-2026-12.md`: file, removed line
   (quoted, no private data), reason (one of: in the code, duplicate, history, enforced by
   `<gate>`, emphasis, other + words). Every removed line is listed. Lines that only lose
   emphasis are one row each.
6. **Budget:** `tools/agent-context-budget.json` goes down to the new size plus a margin of
   about 5%. Never up. Report bytes before and after for every file and for
   `tools/agent-context-bytes.sh`.

## Done when

- [x] The ledger lists every removed line; a `git diff` of the audited files shows no removal that is not in it (the check: remove each ledger line from the "before" text, compare; or `git diff -U0` against the ledger by hand, shown in the report).
- [x] No kept line was needed by a gate or a test: `tools/check-rule-globs.py` and `tools/check-scenarios.py` pass (they read some of these files).
- [x] Every privacy rule, secret rule, and "do not run builds on lab" rule is still in `AGENTS.md`, word for word in meaning (the report names each).
- [x] The budget gate passes at the lower number. Bytes before and after are in the report.
- [x] No golden change, no code change.

## How to check

`TARGET_VOLUME=lw-target-0160 scripts/ci.sh --docker` passes.
Rejects: a ledger that omits one removed line, or a budget that goes up, fails the Done-when checks.
Files you own: `AGENTS.md`, `CLAUDE.md`, `docs/process/coordinator.md`,
`docs/process/rules-map.md`, `docs/process/context-audit-2026-12.md`,
`.claude/agents/*.md`, `.claude/skills/*/SKILL.md`, `tools/agent-context-budget.json`,
`CHANGELOG.md`. Private data: none in the ledger (public repository).

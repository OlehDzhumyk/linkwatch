---
id: 0368
title: "Canon audit 2026-12-07: handoff check, red-first and lever rules, reviewer questions 9-10, learning loop"
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Canon audit of linkwatch by the agent-workflows coordinator (2026-12-07; owner approved the fixes).
The canon templates are in the agent-workflows project (`templates/`); the brief gives the path.
Kept on purpose: `ak merge` and `ak hook stop` instead of template scripts, the AGENTS.md byte
budget, neon only on risky paths, Docker volume rules.

## Done when

- [ ] `.claude/skills/coordinate/handoff-check.sh` copied from the canon; it passes on the current
      `HANDOFF.md`. Its canon test (`scripts/test-handoff-check.sh`) runs green here.
- [ ] `docs/process/coordinator.md` rules 9 and 13 name no "Counts" section (numbers come from
      scripts, not hand counters); rule 9 says to run handoff-check.sh at the end of each wave.
- [ ] Worker rules (brief skill template): red-first (a bug or behaviour change starts with a test
      that fails on the base; keep the red output for the report) and the lever line (bulk edit:
      first unit by hand, then a script; diff the two; commit the script).
- [ ] Reviewer briefs and `.claude/agents/quality-reviewer.md`: questions 9 (Invariants, Hard cases,
      SELF-REVIEW evidence) and 10 (bulk change needs a rerunnable script).
- [ ] `.claude/skills/reflect/` and `.claude/skills/decision-log/` from the canon, adapted to
      linkwatch paths; `scripts/log-decision.sh` with its test; `.audit/` in `.gitignore`.
- [ ] Optional: deny rows for `*.pem` and `*.key` (Read, Edit) in `.claude/settings.json`.
- [ ] Owned files: `.claude/skills/**`, `.claude/agents/quality-reviewer.md`, `.claude/settings.json`,
      `docs/process/coordinator.md`, `scripts/log-decision.sh`, `scripts/test-decision-log.sh`,
      `scripts/test-handoff-check.sh`, `.gitignore`, `tasks/0368-*.md`

## How to check

`sh scripts/test-handoff-check.sh`; `sh scripts/test-decision-log.sh`; `ak check fast`; `ak ci remote`.

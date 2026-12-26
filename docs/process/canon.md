# Canon state

linkwatch follows the agent-workflows canon (`templates/` and WORKFLOW in the agent-workflows
project). At the end of each wave the coordinator reads the canon `CHANGES.md` rows newer than the
commit below. It ports each row or adds it to the table, then updates the commit.

Canon commit: `808ddaf` (2026-12-07). Checked rows up to `e3848da` (`bbaa385`, `013e9bb`: budget tier profiles, nothing required).

## Deliberate differences

| Canon | linkwatch | Reason |
|---|---|---|
| canon merge-agent and stop-verify scripts | `ak merge`, `ak hook stop` | agent-kit gives the same gates (owned files, report, review, tests, privacy) with one tool; linkwatch tests agent-kit |
| AGENTS.md size advice | byte budget in the `context-bytes` gate (`.agent-kit.toml`) | a hard limit stops growth; canon `93c967e` is covered by it |
| Second-family review on each branch | one reviewer for each branch | owner 2026-12-26: Opus 5.6 reviews branches; one neon run on the risky paths at the end of a wave |
| Docker rules in the template | volume `lw-target-local` only, one local-Docker worker | the laptop is shared with other projects and their containers |
| `handoff-check.sh` check 4 counts lines before a "Counts" heading | counts every line | linkwatch has no "Counts" section (no hand counters, rule 9) |
| scripts run with `bash` | copied scripts re-exec in bash when run with `sh` | briefs and CI run them with `sh`; dash on Linux fails on bash syntax |
| `verify-app` skill | not copied | the golden fixtures and `scripts/ui-demo.mjs` cover the app; open when a UI task needs screenshots |
| `prune`, `mine-transcripts` skills | not copied | worktree cleanup is `ak merge --finish` plus a coordinator pass; no transcript mining planned |
| `coordinate/SKILL.md` (canon `e149727`: a coordinator started by an agent reads the skill file) | no `SKILL.md`; `.claude/skills/coordinate/` holds only the canon script `handoff-check.sh`, and CI runs its test; the coordinator uses `ak handoff check` and reads `docs/process/coordinator.md` and `HANDOFF.md` | linkwatch coordinator rules live in `coordinator.md`; a thread message names that file |

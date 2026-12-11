---
id: 0159
title: Q3: guard against lost work, Stop hook with verify-fast.sh, Rejects line in briefs
status: done
priority: p1
size: s
depends: 0157
branch: t3/irreversible-guard-stop-verify
---

## Why

Owner decisions (2026-12-02), from the Anthropic talk "Lydia Hallie" (agent-workflows
`SOURCES.md` S1). A worker must not throw away uncommitted work, must not finish while the fast
check is red, and a brief for a behaviour change must say what a wrong answer looks like.
Model: Sonnet. Start after 0157 and after branch `t3/audit-workflow-hardening` is merged: this
task builds on its `guard_git.py` and its `coordinator.md` text (0157 edits `coordinator.md` too).

## Items (one commit each)

1. **Irreversible commands.** Extend `.claude/hooks/guard_git.py` (not a second parser) so that
   `guard.sh` blocks, in every checkout and also behind `git -C`, `env`, `sudo` and `sh -c`:
   `git reset --hard`, `git clean` with `-f`/`--force` (also in a bundle: `-fd`, `-xdf`),
   `git checkout --` and `git checkout .`, `git restore <path>` without `--staged` (also with
   `--worktree`), `git stash drop` and `git stash clear`. Allowed: `git reset --soft`, `--merge`,
   `--mixed` and `git reset HEAD <file>`; `git clean -n`; `git checkout -b <b>` and
   `git checkout <branch>`; `git restore --staged <path>`; `git stash push|pop|list|apply`.
   `merge.sh` runs `git reset --hard "$before"` inside the script after red CI (undo step). The
   guard checks only commands that an agent types, not what a script runs inside, so the script
   needs no change. A coordinator who runs `git reset --hard` by hand uses `git reset --merge`
   (allowed). Run `merge.test.sh` and state in the report that it passes unchanged.
   The block message says: commit or `git stash push`
   instead.
   Copy the 23 "Irreversible" cases from
   `~/Developer/agent-workflows/templates/scripts/test-hooks.sh` into `guard.test.sh` (adapt the
   format; main and worktree directories), plus: `git -C <dir> reset --hard`, `env git clean -fd`,
   `bash -c "git reset --hard"`, a second line, and `echo "git reset --hard"` (allowed: text).
   Done when: the new rows pass, fail on the old `guard.sh`, and `guard.test.sh` passes.
2. **Stop hook for workers.** Port
   `~/Developer/agent-workflows/templates/.claude/hooks/stop-verify.sh` to
   `.claude/hooks/stop-verify.sh` in POSIX sh with python3, like the other hooks (no `jq`; fails
   open on unreadable input, because a broken Stop hook must not trap the agent). It runs only
   in a linked worktree, runs `scripts/verify-fast.sh`, and turns any failure into exit 2 with the
   last 30 lines. Register it under `Stop` and `SubagentStop` in `.claude/settings.json`.
   `scripts/verify-fast.sh`: under about 60 s, no Docker, no network. Steps: `cargo fmt --all
   --check` (rustfmt does not compile), `python3 tools/tasks.py check`, `sh .claude/hooks/guard.test.sh`,
   `sh tools/privacy-check.sh`, and `cargo clippy --locked --all-targets -- -D warnings` only
   when `cargo check` can build here (the Mac cannot: netlink); otherwise it prints
   `clippy skipped: this host cannot compile` and goes on. Full CI stays in `merge.sh`. Add rows to
   `guard.test.sh` for the hook: main checkout allowed, worktree with a red `verify-fast.sh` gives 2,
   green gives 0, no script gives 0, unreadable input gives 0.
3. **`Rejects:` line.** In `docs/process/coordinator.md` "Brief template" add
   `Rejects: <one pass/fail check that FAILS on the most plausible wrong implementation>;
   required for a behaviour change (for a refactor: "no golden file changes")`. Add it to the
   `/brief` skill (`.claude/skills/brief/SKILL.md`, step 4): the skill writes one for every
   behaviour-change task, and asks the owner when it cannot name one. Add a "Report" word:
   the agent shows the Rejects check output.
4. **Docs.** CHANGELOG `Unreleased` / Internal (one entry); `HANDOFF.md` State line: what the
   hooks block now. Update the `guard.sh` header comment.

## Done when

- [x] Every Irreversible row of the template passes in `guard.test.sh`; each fails on the old guard (run it against `git show master:.claude/hooks/guard.sh`).
- [x] The Stop hook rows pass; `scripts/verify-fast.sh` runs green in this worktree in under 60 s (time shown in the report).
- [x] The brief template and `/brief` have `Rejects:`.
- [x] Full CI passes. No golden change.

## How to check

`TARGET_VOLUME=lw-target-0159 scripts/ci.sh --docker` passes.
Files you own: `.claude/hooks/guard_git.py`, `.claude/hooks/guard.sh`, `.claude/hooks/guard.test.sh`,
`.claude/hooks/stop-verify.sh`, `.claude/settings.json`, `scripts/verify-fast.sh`,
`docs/process/coordinator.md`, `.claude/skills/brief/SKILL.md`, `CHANGELOG.md`, `HANDOFF.md`.
Rejects: the old `guard.sh` passes `git reset --hard` and `git clean -fd` (the rows must fail on it).

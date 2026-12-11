---
id: 0181
title: H7: guard_git.py bypasses and heredoc false block; stop-verify must not trap an agent (review 2)
status: done
priority: p1
size: m
depends: 
branch: t3/guard-bypasses-stop-hook-loop
---

## Why

Opus review 2026-12-02, CONFIRMED by running each case. (1) `.claude/hooks/guard_git.py`
bypasses: `timeout 5 git reset --hard` (`timeout` is not in `WRAPPERS`), `g=git; $g push --force`,
`$(echo git) reset --hard`, `git -c alias.x="reset --hard" x`, `echo reset --hard | xargs git`,
`env -S "git reset --hard"`. (2) Work loss the guard does not see (`discards_work`): `git checkout
HEAD file.rs` (no `--`), `git switch -f`, `git switch --discard-changes`, `git rm -f x`,
`find . -exec git checkout -- {} \;`. (3) Remote loss from the main checkout: `git push --mirror`
and `git push origin :master` (or `--delete`) return `ok`. (4) False block: a heredoc body that
writes a doc with a line `git reset --hard` is parsed as a command (`guard.sh:30` strips heredocs
for the `.env` rule; `guard_git.py` does not). (5) `.claude/hooks/stop-verify.sh:12-34` never reads
`stop_hook_active`: a worker whose base has a red `tools/tasks.py check` or a privacy finding in
a file it may not edit gets exit 2 on every Stop; a read-only reviewer subagent in a red
worktree gets the same through `SubagentStop`. On the Mac every Stop runs a full `cargo check`
(`verify-fast.sh:25`), not "seconds". Model: Sonnet. Kind: tooling (fixes of existing hooks).

## Done when

- [x] Rows in `.claude/hooks/guard.test.sh`, each failing on the old hook (show it): every bypass above blocked (add `timeout`, `nice`, `command` wrappers; block a `$`-word or `$(...)` in the program position; `-c alias.*`; `xargs git`; `env -S`), the work-loss forms (`checkout <rev> <path>`, `switch -f|--discard-changes`, `rm -f`) and the remote forms (`--mirror`, `:ref`, `--delete`) blocked, the heredoc body not blocked.
- [x] Safe commands still pass (`restore --staged`, `checkout -b`, `stash push`, `push origin master` in the main checkout).
- [x] `stop-verify.sh` exits 0 when `stop_hook_active` is true (and after at most 2 blocks in a row, state how you count), and `verify-fast.sh` skips `cargo check` unless it is fast or the host can compile (say what you chose). Rows for both.
- [x] Rules-map rows H4, H5, C4 keep matching.
- [x] Full CI passes, except one step outside this task (red at `cargo deny`: yanked `pin-project-lite 0.2.18` in `Cargo.lock`, not from this task; steps before it pass, hook tests, merge tests and ratchets were run by hand and pass.)

## How to check

`TARGET_VOLUME=lw-target-0181 scripts/ci.sh --docker` passes.
Files you own: `.claude/hooks/**`, `scripts/verify-fast.sh`, `docs/process/rules-map.md` (rows of these hooks), `CHANGELOG.md`, `tasks/done/0181-*.md`.

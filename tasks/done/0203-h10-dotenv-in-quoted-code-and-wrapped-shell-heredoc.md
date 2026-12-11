---
id: 0203
title: H10: the dotenv rule sees a path inside quoted code; a heredoc into a wrapped shell is checked (review 4, must fix)
status: done
priority: p1
size: s
depends: 
branch: t3/dotenv-guard-quoted-heredoc
---

## Why

Opus review 4, quality 2, 8, 9 and architecture 7, 10. 0186 made the dotenv rule weaker.

1. `guard_git.py` `DOTENV` wants `.env` at the end of a word with only `/ = < >` before it. Blocked
   before, allowed now: a `python3 -c` or `node -e` one-liner that opens the dotenv file inside
   quotes. Never blocked: `@`-prefixed upload (curl `-F f=@…`), a `*` suffix, a `.bak` suffix chain.
   Add `' " ( @ :` before and `' " ) , ; *` after; allow `.bak` chains. Rows in `guard.test.sh`.
2. `SHELL_AFTER_HEREDOC` misses a shell behind a wrapper (`| env bash`, `| sudo sh`, `| xargs sh`).
3. Restore the deleted `guard.test.sh` check that `verify-fast.sh` runs no `cargo check`
   (`scripts/verify-fast.sh:12` documents the decision), or write the reason in the task.
4. First line of the `guard_git.py` docstring: it also holds the `secret` and `depth` rules.

Model: Sonnet. Kind: hooks (check born from review). Read no real dotenv file; test rows are strings.

## Done when

- [x] New rows fail on master and pass on the branch; `guard.test.sh` green; file under 500 lines.

## How to check

`sh .claude/hooks/guard.test.sh`, then `TARGET_VOLUME=lw-target-0203 scripts/ci.sh --docker`.
Files you own: `.claude/hooks/**`, `docs/process/rules-map.md`, `tasks/done/0203-*.md`.

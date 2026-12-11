---
id: 0186
title: H9: hooks use one parser (guard_git words) for the .env rule; heredoc into a shell; depth bound fails closed (review 3)
status: done
priority: p1
size: s
depends: 
branch:
---

## Why

Opus review 3 (fc215dc..cd54699), architecture and quality. Spot-checked: `guard_git.py:58,79`
(`SHELL_READS_HEREDOC` looks only at the text before `<<`) and `guard.sh:32-34` (own heredoc and
quote regexes).

1. MUST: the `.env` check in `guard.sh` fails open. Input A: `cat ".env" && echo "a b"` (the quote
   regex joins the text between two quotes). Input B: `bash <<'EOF'` with the body line `cat .env`.
   Fix: run the `.env` test on the words from `guard_git.words()` / `simple_commands()` after
   `strip_heredocs()`; delete the second parser (`guard.sh:29-34`). Add A and B as rows in
   `guard.test.sh`; add the case to the H6a gap column in `docs/process/rules-map.md`.
2. A heredoc piped into a shell passes: `cat <<'EOF' | sh` and `<<EOF bash` (the shell name comes
   after `<<`). Fix: also test `m.group(3)`. Add both as rows.
3. `MAX_DEPTH` (`guard_git.py` about lines 361, 375, 405) returns `ok` at the bound: nesting 4 levels
   fails open. Return the block result. Add a row.
4. `guard_git.py:254` rewrites `short_flag()` (line 201): use `short_flag(args, "f")`.
5. Delete the row in `guard.test.sh` (about lines 446-447) that greps the source of `verify-fast.sh`
   for `cargo check`; the `--plan` rows test the behaviour. Delete the `guard.sh:55-57` comment that
   repeats the `guard_git.py` docstring (add to the 0183 scope; do both here if 0183 has not merged).

Model: Sonnet. Kind: hooks. Check-born-from-review (allowed under the freeze).

## Done when

- [x] Rows for A, B, item 2 and item 3 fail on master and pass on the branch. `guard.test.sh` is green.
- [x] `guard.sh` has no heredoc or quote regex of its own. `guard_git.py` stays under 500 lines.

## How to check

`sh .claude/hooks/guard.test.sh`, then `TARGET_VOLUME=lw-target-0186 scripts/ci.sh --docker`.
Files you own: `.claude/hooks/guard.sh`, `.claude/hooks/guard_git.py`, `.claude/hooks/guard.test.sh`, `docs/process/rules-map.md`, `tasks/done/0186-*.md`.

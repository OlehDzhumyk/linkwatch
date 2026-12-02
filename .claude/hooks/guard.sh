#!/bin/sh
# Claude Code PreToolUse hook for Bash. Exit 2 blocks a command (stderr is shown to the agent).
# A seatbelt for the mechanical cases of AGENTS.md "Ways to hurt yourself", not a security
# boundary. Blocks:
#   * builds and tests on the measuring host (`ssh lab ... cargo|rustc|npm`), ADR 0005
#   * git push, merge or rebase from an agent worktree (agents commit and stop), and
#     force push anywhere (guard_git.py)
#   * git reset --hard, clean -f, checkout -- or . or `<rev> <path>`, switch -f, rm -f, restore
#     without --staged, stash drop|clear: they throw away uncommitted work (guard_git.py; `reset
#     --merge` and `stash push` are fine)
#   * git push --mirror, --delete, -d, --prune or a `:ref` refspec: they remove remote refs
#   * git commit with the no-verify flag
#   * docker stop|kill|rm|restart|prune and volume rm (other sessions' containers live there)
#   * reading or writing .env files (secrets); .env.example is allowed
# Fails closed: input it cannot read or parse, a missing python3 or a broken pattern blocks the
# command. Tests: .claude/hooks/guard.test.sh.
set -u
block() { printf 'BLOCKED by .claude/hooks/guard.sh: %s\n' "$1" >&2; exit 2; }
input=$(cat) || block "cannot read the hook input; command not checked"
# Line 1: the working directory of the session ("" if absent). The rest: the command.
parsed=$(printf '%s' "$input" | python3 -I -c '
import json, sys
d = json.load(sys.stdin)
t = d["tool_input"]
c = t.get("command", "")
w = d.get("cwd", "")
if not isinstance(c, str) or not isinstance(w, str):
    raise TypeError("command and cwd must be strings")
import re
# A dotenv file named as a path: `.env`, `./.env`, `dir/.env.local`; not `process.env` and not
# `.env.example`. Heredoc bodies and quoted prose (a quoted string with a space) are not paths.
s = re.sub(r"<<-?\s*([\x27\x22]?)(\w+)\1[^\n]*\n.*?^\s*\2\s*$", "", c, flags=re.S | re.M)
s = re.sub(r"\x22[^\x22]*\s[^\x22]*\x22|\x27[^\x27]*\s[^\x27]*\x27", "", s)
pat = r"(?:^|[\s/=<>\x22\x27(])\.env(?:\.(?!example(?:[\s\x22\x27;&|)<>]|$))[\w-]+)?(?=[\s\x22\x27;&|)<>]|$)"
print(w.replace("\n", " "))
print("secret" if re.search(pat, s) else "ok")
print(c)
') || block "cannot parse the hook input (python3 or JSON problem); command not checked"
cwd=$(printf '%s\n' "$parsed" | sed -n 1p)
secret=$(printf '%s\n' "$parsed" | sed -n 2p)
cmd=$(printf '%s\n' "$parsed" | sed 1,2d)
[ -n "$cmd" ] || exit 0
[ -n "$cwd" ] || cwd=$(pwd)

# has PATTERN: 0 on a match. grep status 2 is a pattern or I/O error: block instead of allowing.
has() {
  printf '%s' "$cmd" | grep -Eq "$1"
  rc=$?
  [ "$rc" -le 1 ] || block "internal error in a guard pattern; command not checked"
  [ "$rc" -eq 0 ]
}

has 'ssh[[:space:]]+([^[:space:]]+[[:space:]]+)*lab([[:space:]]|$).*(cargo|rustc|npm|make)' &&
  block "no builds or tests on the measuring host lab (ADR 0005); use scripts/ci.sh --docker"
# git rules (guard_git.py): force push, remote ref loss and commands that throw away uncommitted
# work anywhere; push, merge or rebase in an agent worktree (the session directory, a `cd` before
# it, or `git -C <dir>`). It reads heredoc bodies as text and sees through wrappers and variables.
here=$(cd "$(dirname "$0")" && pwd) || block "cannot find the hook folder; command not checked"
git_rule=$(python3 -I "$here/guard_git.py" "$cwd" "$cmd") || block "guard_git.py failed; command not checked"
case "$git_rule" in
  ok) ;;
  force) block "no force push (--force, -f, --force-with-lease, +refspec); ask the owner" ;;
  worktree) block "agents do not push, merge or rebase from a worktree; commit and report" ;;
  remote) block "this removes or overwrites remote refs (--mirror, --delete, --prune, :ref); ask the owner" ;;
  irreversible) block "this throws away uncommitted work; commit it or run git stash push instead" ;;
  *) block "unexpected guard_git.py result; command not checked" ;;
esac
# git global options (-C dir, -c k=v, --no-pager) may stand before the subcommand.
gitopts='git([[:space:]]+(-[Cc][[:space:]]+[^[:space:]]+|--(no-pager|paginate|bare|no-optional-locks|no-replace-objects|(git-dir|work-tree|namespace)=[^[:space:]]+)|-[Pp]))*'
has "${gitopts}[[:space:]]+commit.*--no-verify" && block "no --no-verify"
has 'docker[[:space:]]+(stop|kill|rm|restart|system[[:space:]]+prune|container[[:space:]]+(stop|kill|rm|prune)|volume[[:space:]]+(rm|prune))' &&
  block "do not stop or remove Docker containers or volumes; other sessions use them"
[ "$secret" = ok ] || block "do not read or write .env files; they hold secrets"
exit 0

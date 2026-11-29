#!/bin/sh
# Claude Code PreToolUse hook for Bash. Exit 2 blocks a command (stderr is shown to the agent).
# A seatbelt for the mechanical cases of AGENTS.md "Ways to hurt yourself", not a security
# boundary. Blocks:
#   * builds and tests on the measuring host (`ssh lab ... cargo|rustc|npm`), ADR 0005
#   * git push from an agent worktree (agents commit and stop)
#   * git commit --no-verify
#   * docker stop|kill|rm|restart|prune and volume rm (other sessions' containers live there)
#   * LINKWATCH_UPDATE_GOLDEN=... unless LW_ALLOW_GOLDEN=1 is set in the session environment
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
print(w.replace("\n", " "))
print(c)
') || block "cannot parse the hook input (python3 or JSON problem); command not checked"
cwd=$(printf '%s\n' "$parsed" | sed -n 1p)
cmd=$(printf '%s\n' "$parsed" | sed 1d)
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
# git global options (-C dir, -c k=v, --no-pager) may stand before the subcommand.
gitopts='git([[:space:]]+(-[Cc][[:space:]]+[^[:space:]]+|--(no-pager|paginate|bare|no-optional-locks|no-replace-objects|(git-dir|work-tree|namespace)=[^[:space:]]+)|-[Pp]))*'
in_worktree=no
case "$cwd" in */.t3/worktrees/*|*/.claude/worktrees/*) in_worktree=yes ;; esac
has '/\.t3/worktrees/|/\.claude/worktrees/' && in_worktree=yes
if [ "$in_worktree" = yes ]; then
  has "(^|[;&|(\`[:space:]])${gitopts}[[:space:]]+push([[:space:]]|\$)" && block "agents do not push; commit and report"
fi
has "${gitopts}[[:space:]]+commit.*--no-verify" && block "no --no-verify"
has 'docker[[:space:]]+(stop|kill|rm|restart|system[[:space:]]+prune|container[[:space:]]+(stop|kill|rm|prune)|volume[[:space:]]+(rm|prune))' &&
  block "do not stop or remove Docker containers or volumes; other sessions use them"
if [ "${LW_ALLOW_GOLDEN:-}" != 1 ]; then
  # An assignment in front of a command, `export`/`env`, or `docker run -e`; not a mention in text.
  golden_env='(-e[[:space:]]+|--env[= ])LINKWATCH_UPDATE_GOLDEN=|(^|[;&|(])[[:space:]]*((export|env)[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*=[^[:space:]]*[[:space:]]+)*LINKWATCH_UPDATE_GOLDEN='
  has "$golden_env[^[:space:]]" && block "golden files change only for an intended behaviour change; the owner sets LW_ALLOW_GOLDEN=1"
fi
exit 0

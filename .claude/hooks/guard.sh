#!/bin/sh
# Claude Code PreToolUse hook for Bash. Exit 2 blocks a command (stderr is shown to the agent).
# A seatbelt for the mechanical cases of AGENTS.md "Ways to hurt yourself", not a security
# boundary. Blocks:
#   * builds and tests on the measuring host (`ssh lab ... cargo|rustc|npm`), ADR 0005
#   * git push from an agent worktree (agents commit and stop)
#   * git commit --no-verify
#   * docker stop|kill|rm|restart|prune and volume rm (other sessions' containers live there)
set -u
input=$(cat)
cmd=$(printf '%s' "$input" | python3 -I -c 'import json,sys; print(json.load(sys.stdin).get("tool_input",{}).get("command",""))' 2>/dev/null) || exit 0
[ -n "$cmd" ] || exit 0
block() { printf 'BLOCKED by .claude/hooks/guard.sh: %s\n' "$1" >&2; exit 2; }
has() { printf '%s' "$cmd" | grep -Eq "$1"; }

has 'ssh[[:space:]]+([^[:space:]]+[[:space:]]+)*lab([[:space:]]|$).*(cargo|rustc|npm|make)' &&
  block "no builds or tests on the measuring host lab (ADR 0005); use scripts/ci.sh --docker"
case "$(pwd)" in
  */.t3/worktrees/*|*/.claude/worktrees/*)
    has '(^|[;&|[:space:]])git[[:space:]]+push' && block "agents do not push; commit and report" ;;
esac
has 'git[[:space:]]+commit.*--no-verify' && block "no --no-verify"
has 'docker[[:space:]]+(stop|kill|rm|restart|system[[:space:]]+prune|container[[:space:]]+(stop|kill|rm|prune)|volume[[:space:]]+(rm|prune))' &&
  block "do not stop or remove Docker containers or volumes; other sessions use them"
exit 0

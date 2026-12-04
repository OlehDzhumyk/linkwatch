#!/bin/sh
# The fast check of a worker: seconds, no Docker, no network. Full CI stays in scripts/ci.sh.
# The Stop hook (.claude/hooks/stop-verify.sh) runs it in a linked worktree; run it by hand
# from the repository root: sh scripts/verify-fast.sh
# Steps (the first failure stops the run, so the last lines name the cause):
#   1. cargo fmt --all --check        rustfmt does not compile the code
#   2. ak tasks check                 task files (agent-kit; fails when ak is missing)
#   3. .claude/hooks/guard.test.sh    hook tests
#   4. ak privacy, ak ratchet check   private data in tracked files; the pattern ratchet
#   5. cargo clippy                   only on a Linux host (the crates need netlink, so the Mac
#                                     cannot compile them); set VERIFY_FAST_CLIPPY=1 to force it
#                                     or =0 to skip it. No `cargo check` probe: on the Mac it
#                                     compiled the dependencies on every Stop and then failed.
# `--plan` prints the steps that would run and exits (used by guard.test.sh).
set -eu
cd "$(dirname "$0")/.."

step() { printf '== %s\n' "$*"; }

# clippy_mode: "run", or "skip: <reason>"
clippy_mode() {
  case "${VERIFY_FAST_CLIPPY:-auto}" in
    1) echo run ;;
    0) echo "skip: VERIFY_FAST_CLIPPY=0" ;;
    *) if [ "$(uname -s)" = Linux ]; then echo run; else echo "skip: this host cannot compile (not Linux)"; fi ;;
  esac
}

if [ "${1:-}" = "--plan" ]; then
  printf 'fmt\ntasks\nhooks\nprivacy\nratchet\nclippy: %s\n' "$(clippy_mode)"
  exit 0
fi

step "cargo fmt --all --check"
cargo fmt --all --check
step "ak tasks check"
command -v ak >/dev/null 2>&1 || { echo "FAIL: ak not found. Install agent-kit (see tasks/README.md)."; exit 1; }
ak tasks check
step "sh .claude/hooks/guard.test.sh"
sh .claude/hooks/guard.test.sh
step "ak privacy"
ak privacy
step "ak ratchet check"
ak ratchet check

mode=$(clippy_mode)
if [ "$mode" = run ]; then
  step "cargo clippy --locked --all-targets -- -D warnings"
  cargo clippy --locked --all-targets -- -D warnings
else
  echo "clippy $mode"
fi
echo "verify-fast: ok"

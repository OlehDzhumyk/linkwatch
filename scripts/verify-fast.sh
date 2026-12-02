#!/bin/sh
# The fast check of a worker: seconds, no Docker, no network. Full CI stays in scripts/ci.sh.
# The Stop hook (.claude/hooks/stop-verify.sh) runs it in a linked worktree; run it by hand
# from the repository root: sh scripts/verify-fast.sh
# Steps (the first failure stops the run, so the last lines name the cause):
#   1. cargo fmt --all --check        rustfmt does not compile the code
#   2. tools/tasks.py check           task files
#   3. .claude/hooks/guard.test.sh    hook tests
#   4. tools/privacy-check.sh         private data in tracked files
#   5. cargo clippy                   only when `cargo check` builds here; the Mac cannot (netlink)
set -eu
cd "$(dirname "$0")/.."

step() { printf '== %s\n' "$*"; }

step "cargo fmt --all --check"
cargo fmt --all --check
step "python3 tools/tasks.py check"
python3 tools/tasks.py check
step "sh .claude/hooks/guard.test.sh"
sh .claude/hooks/guard.test.sh
step "sh tools/privacy-check.sh"
sh tools/privacy-check.sh

if cargo check --locked --offline --quiet >/dev/null 2>&1; then
  step "cargo clippy --locked --all-targets -- -D warnings"
  cargo clippy --locked --all-targets -- -D warnings
else
  echo "clippy skipped: this host cannot compile"
fi
echo "verify-fast: ok"

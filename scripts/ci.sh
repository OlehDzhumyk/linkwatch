#!/bin/sh
# The checks of .github/workflows/ci.yml (jobs "test", "ui", "hygiene", "deny" and "gates") on any Linux host with Rust
# (clippy) and Node. Use it while the repository has no GitHub remote, or before a push.
#   scripts/ci.sh            # in the source tree
#   scripts/ci.sh --docker   # in a container (IMAGE=..., default deskd-dev-check:latest;
#                            # TARGET_VOLUME=..., default lw-target-ci: its own build cache;
#                            # JOBS=..., default 2: parallel rustc jobs, so several agents fit in memory)
# Tests run in the dev profile: no release build and no LTO (they ran under 2 s; the release
# test build took about 2.5 min). The ignored perf tests still need `--release`.
# The tests run with cargo-nextest when it is installed, else with `cargo test` (same tests).
# The hygiene checks (cargo-machete, typos, actionlint, zizmor, ast-grep) run when installed, else they print
# "skipped: <tool> not installed" (GitHub CI always runs them). The image has none of these and is
# shared with other projects, so do not change it. Install them once into your own target volume;
# the script finds them in $CARGO_TARGET_DIR/tools/bin:
#   docker run --rm -v "$PWD:/repo:ro" -v lw-target-<task>:/target deskd-dev-check:latest \
#     sh /repo/scripts/install-ci-tools.sh /target/tools/bin
# A copy of the tree is checked, so generated files never change your working copy; the
# check fails when committed TypeScript bindings or the compiled UI are not current.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)

if [ "${1:-}" = "--docker" ]; then
  image=${IMAGE:-deskd-dev-check:latest}
  exec docker run --rm -v "$root:/repo:ro" -v "${TARGET_VOLUME:-lw-target-ci}:/target" -v lw-cargo:/root/.cargo/registry \
    -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="${JOBS:-2}" "$image" sh /repo/scripts/ci.sh --in-copy
fi

if [ "${1:-}" != "--in-copy" ]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  tar -C "$root" --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . | tar -C "$work" -xf -
  cd "$work"
else
  # A fixed path: the test binaries hold the path of the source tree (CARGO_MANIFEST_DIR). With a new
  # path on every run, a warm cache gives binaries that look for a deleted folder, and tests fail.
  work=/tmp/linkwatch-ci
  rm -rf "$work" && mkdir "$work"
  tar -C /repo --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . | tar -C "$work" -xf -
  cd "$work"
  # A git worktree has a .git file that points to the owner's home path: no usable git data here.
  if [ -f .git ]; then rm -f .git; fi
fi

export RUSTFLAGS="-D warnings" CARGO_TERM_COLOR=always
# The copy belongs to another user inside a container.
git config --global --add safe.directory "$work" 2>/dev/null || true
# Tests: cargo-nextest when installed, else cargo test. No doctests: the crate has no library target.
if [ -d "${CARGO_TARGET_DIR:-/nonexistent}/tools/bin" ]; then PATH="$CARGO_TARGET_DIR/tools/bin:$PATH"; fi
if cargo nextest --version >/dev/null 2>&1; then runner=nextest; else runner="cargo test"; fi
tests() { if [ "$runner" = nextest ]; then cargo nextest run --locked "$@"; else cargo test --locked "$@"; fi; }
step() { printf '\n== %s\n' "$*"; }
changed() {
  # Compare generated files with the committed copy (the tree is a copy, so plain diff).
  if [ -d .git ]; then git diff --exit-code -- "$@" && test -z "$(git status --porcelain -- "$@")"; fi
}

step "format (cargo fmt --all --check; rustfmt.toml)"
cargo fmt --all --check

# One clippy run for the default features. -D warnings fails the run. too_many_lines is only
# force-warned (RUSTFLAGS "-D warnings" would make it an error): the size ratchet judges it.
step "clippy"
clippy_json=$(mktemp)
rc=0
cargo clippy --locked --all-targets --message-format=json -- -D warnings --force-warn clippy::too_many_lines >"$clippy_json" || rc=$?
python3 tools/size-ratchet.py render <"$clippy_json"
test "$rc" -eq 0
step "privacy check (generic patterns; personal ones in .git/info/privacy-patterns)"
sh tools/privacy-check.sh
step "task files (tasks/README.md)"
python3 tools/tasks.py check && python3 tools/test_tasks.py
# Core purity (task G5): ast-grep rules for the pure core, and the tests of the rules.
step "core purity (ast-grep scan and rule tests; rules/README.md)"
# Every core rule checks some file and every core file has its rules (no ast-grep needed).
python3 tools/test_check_rule_globs.py
python3 tools/check-rule-globs.py
if command -v ast-grep >/dev/null 2>&1; then
  ast-grep test --skip-snapshot-tests
  ast-grep scan --error
else
  echo "skipped: ast-grep not installed"
fi
# Commit trailers (task G6). The range is the commits of this branch: from the merge-base with master.
# A worktree copy in Docker has no usable git data: the check then skips (run it on the host).
step "commit trailers (tools/check-trailers.py)"
python3 tools/test_check_trailers.py
if base=$(git merge-base master HEAD 2>/dev/null || git merge-base origin/master HEAD 2>/dev/null); then
  python3 tools/check-trailers.py "$base..HEAD"
else
  echo "skipped: no git data or no master branch to compare with"
fi
# Hygiene tools (task G3): run when installed, else say so. zizmor runs offline here (no token);
# GitHub CI also runs its online audits.
hygiene() { # tool command...
  tool=$1
  shift
  if command -v "$tool" >/dev/null 2>&1; then "$@"; else printf 'skipped: %s not installed\n' "$tool"; fi
}
step "unused dependencies (cargo-machete)"
hygiene cargo-machete cargo-machete .
step "spelling (typos; _typos.toml)"
hygiene typos typos
step "workflow lint (actionlint)"
# The copy may have no .git, and actionlint finds the project through it: name the files.
hygiene actionlint actionlint .github/workflows/*.yml
step "workflow security (zizmor, offline)"
hygiene zizmor zizmor --offline --no-progress .
# cargo-deny (deny.toml) is in the image; the advisory database needs network access.
step "dependency policy (cargo deny: advisories, licences, bans, sources)"
hygiene cargo-deny cargo deny --locked check
step "agent hook tests (.claude/hooks)"
sh .claude/hooks/guard.test.sh
step "agent context budget (AGENTS.md + CLAUDE.md)"
test "$(tools/agent-context-bytes.sh)" -le "$(python3 -c 'import json;print(json.load(open("tools/agent-context-budget.json"))["bytes"])')"
step "size ratchet (functions and files; AGENTS.md, Size rules)"
python3 tools/size-ratchet.py check <"$clippy_json"
step "tests ($runner)"
tests
# The same tests under another time zone and a non-C locale (task G7): a result must not depend on
# them. Pacific/Chatham has a +12:45/+13:45 offset. Turkish has the dotless i, which breaks
# case-insensitive code. Without that locale (a minimal image) use C.UTF-8, else the zone only.
locale_name=C
for want in 'tr_TR\.utf-?8' 'C\.utf-?8'; do
  found=$(locale -a 2>/dev/null | grep -iE "^${want}\$" | head -n 1 || true)
  if [ -n "$found" ]; then locale_name=$found; break; fi
done
step "tests under TZ=Pacific/Chatham LC_ALL=$locale_name ($runner)"
(export TZ=Pacific/Chatham LC_ALL="$locale_name"; tests)
# The core alone must build, pass clippy and pass its tests. Clippy and the tests compile it,
# so there is no separate build step.
step "clippy without extension features"
cargo clippy --locked --all-targets --no-default-features -- -D warnings
step "tests without extension features ($runner)"
tests --no-default-features
step "API bindings are current"
changed src/web/ui/src/api
step "UI: install, type check, build"
npm ci --ignore-scripts --no-audit --no-fund
npm run check
npm run build
step "UI: CSP audit"
# A bare `! grep` does not stop the script under `set -e`; test the result.
if grep -rnE "innerHTML|outerHTML|insertAdjacentHTML|document\.write|eval\(|new Function|style=|\.style\." src/web/ui/src src/web/ui/index.html; then exit 1; fi
step "compiled UI is current"
changed src/web/ui/dist src/web/ui/src/api
printf '\nci: all checks passed\n'

#!/bin/sh
# The checks of .github/workflows/ci.yml (jobs "test", "ui", "hygiene", "deny" and "gates") on any Linux host with Rust
# (clippy) and Node. Use it while the repository has no GitHub remote, or before a push.
#   scripts/ci.sh            # in the source tree
#   scripts/ci.sh --in-place # in the tree itself (the device CI: ci/remote.conf, task 0248)
#   scripts/ci.sh --host-checks  # only trailers and `ak check host`, on the host (before the device CI)
#   scripts/ci.sh --docker   # in a container (IMAGE=..., default deskd-dev-check:latest;
#                            # TARGET_VOLUME=..., default lw-target-ci: its own build cache, with one
#                            # folder per worktree and file times from file contents, as in
#                            # scripts/verify-changed.sh (tasks 0360, 0366);
#                            # JOBS=..., default 2: parallel rustc jobs, so several agents fit in memory;
#                            # the build waits for a slot of `ak heavy`: heavy.slots, default 2)
# Tests run in the dev profile: no release build and no LTO (they ran under 2 s; the release
# test build took about 2.5 min). The ignored perf tests still need `--release`.
# The tests run with cargo-nextest when it is installed, else with `cargo test` (same tests).
# The hygiene checks (cargo-machete, typos, actionlint, zizmor) need tools that the image
# does not have, and the image is shared with other projects, so it stays as it is. With --docker
# the script installs them into your target volume (tools/bin at its top, one run of
# scripts/install-ci-tools.sh; a later run finds them and does nothing). OFFLINE=1 skips the
# install: a missing tool then prints "skipped: <tool> not installed", and the last line says
# "passed with N skipped gates". Without --docker the script uses the tools it finds.
# --docker also checks the commit trailers on the host first: a Docker copy of a worktree has no
# git data, and a missing trailer must stop the run before a merge, not after the push.
# The same steps run in .github/workflows/ci.yml. Only GitHub (or FULL=1) runs the tests without
# extension features. Only GitHub runs: the static musl builds, the Debian and rpm
# packages, gitleaks, and the online audits of zizmor.
# A copy of the tree is checked, so generated files never change your working copy; the
# check fails when committed TypeScript bindings or the compiled UI are not current.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)

# Commit trailers (task G6): the range is the commits of this branch, from the merge-base with
# origin/master (what CI compares with), else with the local master. Needs git data and ak
# (`ak trailers`, rules [check.trailers.*] in .agent-kit.toml; task 0327).
# Sets host_skips when the check cannot run.
host_skips=0
trailers() {
  base='' used=''
  for ref in origin/master master; do
    if base=$(git merge-base "$ref" HEAD 2>/dev/null); then used=$ref; break; fi
  done
  if [ -z "$used" ]; then
    echo "skipped: commit trailers (no origin/master or master to compare with)"
    host_skips=$((host_skips + 1))
  else
    echo "range: $base..HEAD (merge-base with $used)"
    ak trailers "$base..HEAD"
  fi
}

# The gates of agent-kit (tasks 0245, 0257, 0327): the set `host` of .agent-kit.toml (task files,
# private patterns, the pattern and file-size ratchet, doc paths, the agent context budget, the core
# tree of ARCHITECTURE 3.5). The container images have no `ak`, so --docker and the device CI run
# them on the host first. A missing `ak` fails the run.
ak_checks() {
  command -v ak >/dev/null 2>&1 ||
    { echo "FAIL: ak not found. Install agent-kit (cargo install ... ak-cli, see tasks/README.md)."; return 1; }
  ak check --keep-going host
}

# --host-checks: only the checks that need the host (trailers, `ak check host`), for the device CI:
# `merge.ci_remote_command` (the owner's agent-kit project file) runs it before ci-remote.sh, and
# the container of the device CI skips them (ENV in ci/Containerfile).
if [ "${1:-}" = "--host-checks" ]; then
  cd "$root"
  printf '\n== commit trailers (ak trailers, on the host)\n'
  trailers
  printf '\n== ak check host (on the host)\n'
  ak_checks
  exit 0
fi

if [ "${1:-}" = "--docker" ]; then
  image=${IMAGE:-deskd-dev-check:latest}
  volume=${TARGET_VOLUME:-lw-target-ci}
  printf '\n== commit trailers (ak trailers, on the host)\n'
  cd "$root"
  trailers || exit 1
  printf '\n== ak check host (on the host)\n'
  ak_checks || exit 1
  if [ -z "${OFFLINE:-}" ]; then
    printf '\n== hygiene tools (scripts/install-ci-tools.sh, cached in volume %s)\n' "$volume"
    docker run --rm -v "$root:/repo:ro" -v "$volume:/target" "$image" sh /repo/scripts/install-ci-tools.sh /target/tools/bin ||
      { echo "FAIL: the tools did not install (no network?). Use OFFLINE=1 to run without them."; exit 1; }
  fi
  # At most heavy.slots (default 2) heavy jobs at a time on this machine, from any worktree or
  # repository (`ak heavy`, task 0257), so more agents can work than can compile (Docker on the Mac
  # has about 8 GB). `ak heavy status` shows the slots and the waiters.
  trap 'exit 130' INT TERM
  ak heavy run -- docker run --rm -v "$root:/repo:ro" -v "$volume:/target" -v lw-cargo:/root/.cargo/registry \
    -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="${JOBS:-2}" -e CI_TRAILERS_ON_HOST=1 -e CI_TASKS_ON_HOST=1 -e CI_HOST_SKIPS="$host_skips" -e FULL="${FULL:-}" \
    -e VERIFY_CHANGED_TREE="$(sh scripts/verify-changed.sh --tree-key)" -e VERIFY_CHANGED_LIVE="$(sh scripts/verify-changed.sh --live-keys)" \
    -e CI_TOOLS_DIR=/target/tools/bin \
    "$image" sh /repo/scripts/verify-changed.sh --in-tree-target sh /repo/scripts/ci.sh --in-copy
  exit 0
fi

# copy_tree FROM: the files of FROM into $work. The status of a pipe is the one of its last command: a
# file tells that the first tar failed (as in scripts/verify-changed.sh). Else the checks would run on
# a part of the tree.
copy_tree() {
  copy_failed=$work.copy-failed
  rm -f "$copy_failed"
  { tar -C "$1" --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . || : >"$copy_failed"; } |
    tar -C "$work" -xf -
  if [ -e "$copy_failed" ]; then
    rm -f "$copy_failed"
    echo "FAIL: the copy of the source tree failed (tar); no check ran"
    exit 1
  fi
}

if [ "${1:-}" = "--in-place" ]; then
  # The device CI (ci/remote.conf, task 0248): the tree is already a fresh copy at a fixed path
  # (/work/src) in a container, with one commit of git data. Check it where it is.
  work=$(pwd -P)
elif [ "${1:-}" != "--in-copy" ]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  copy_tree "$root"
  cd "$work"
else
  # A fixed path: the test binaries hold the path of the source tree (CARGO_MANIFEST_DIR). With a new
  # path on every run, a warm cache gives binaries that look for a deleted folder, and tests fail.
  work=/tmp/linkwatch-ci
  rm -rf "$work" && mkdir "$work"
  copy_tree /repo
  cd "$work"
  # A git worktree has a .git file that points to the owner's home path: no usable git data here.
  if [ -f .git ]; then rm -f .git; fi
  sh scripts/verify-changed.sh --stamp-sources
fi

export RUSTFLAGS="-D warnings" CARGO_TERM_COLOR=always
# Proptests take their seed from here (ProptestConfig::default reads it), so a red run gives the
# same cases again: rerun with the same value. Set another value to explore other cases.
export PROPTEST_RNG_SEED="${PROPTEST_RNG_SEED:-20261130}"
# The copy belongs to another user inside a container.
git config --global --add safe.directory "$work" 2>/dev/null || true
# Tests: cargo-nextest when installed, else cargo test. No doctests (`doctest = false` in each library
# crate). The root Cargo.toml lists every crate in `default-members`, so no command needs `--workspace`.
tools=${CI_TOOLS_DIR:-${CARGO_TARGET_DIR:-/nonexistent}/tools/bin}
if [ -d "$tools" ]; then PATH="$tools:$PATH"; fi
if cargo nextest --version >/dev/null 2>&1; then runner=nextest; else runner="cargo test"; fi
# The device CI sets CI=1, and then cargo builds without incremental data. Its target volume stays
# between the runs, and each run gives every file a new time, so cargo starts rustc for every crate
# of the workspace again; the incremental data makes that short (rustc compares the content itself).
# Only for the test builds: with clippy too, the target was 9.4 GB (one run, task 0602), and a host
# empties the target above its limit (`target_max_mb` of agent-kit). Line tables only, as on GitHub:
# a panic still names the file and the line.
if [ "${1:-}" = "--in-place" ]; then
  export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-line-tables-only}"
  test_incremental=${CARGO_INCREMENTAL:-1}
fi
tests() { (if [ -n "${test_incremental:-}" ]; then export CARGO_INCREMENTAL="$test_incremental"; fi; run_tests "$@"); }
run_tests() { if [ "$runner" = nextest ]; then cargo nextest run --locked "$@"; else cargo test --locked "$@"; fi; }
# Each stage prints its time when the next one starts; `stage_times` lists them at the end, slowest
# first, so a slow stage shows in every log.
stage='' stage_start=0 stage_list=''
stage_end() {
  if [ -z "$stage" ]; then return 0; fi
  took=$(($(date +%s) - stage_start))
  printf -- '-- %s s\n' "$took"
  stage_list="$stage_list$took s  $stage
"
}
step() {
  stage_end
  stage=$*
  stage_start=$(date +%s)
  printf '\n== %s\n' "$stage"
}
stage_times() {
  stage_end
  stage=''
  printf '\n== time of each stage (slowest first; stages under 1 s are left out)\n'
  printf '%s' "$stage_list" | sort -rn | awk '$1 > 0'
  printf '%s' "$stage_list" | awk '{ sum += $1 } END { print sum " s  all stages" }'
}
skipped=${CI_HOST_SKIPS:-0}
skip() { printf 'skipped: %s\n' "$*"; skipped=$((skipped + 1)); }
# Git data is usable only when this copy is the top of its own work tree (a Docker copy of a
# worktree has none). Without it, generated files are compared by a hash taken before the run.
has_git() { [ "$(git rev-parse --show-toplevel 2>/dev/null)" = "$(pwd -P)" ]; }
tree_hash() { # PATH...: one hash of the names and contents of every file below the paths
  python3 -I -c 'import hashlib, os, sys
h = hashlib.sha256()
for top in sys.argv[1:]:
    for d, dirs, files in os.walk(top):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(d, f)
            h.update(p.encode() + b"\0" + open(p, "rb").read() + b"\0")
print(h.hexdigest())' "$@"
}
bindings_before=$(tree_hash src/web/ui/src/api)
ui_before=$(tree_hash src/web/ui/dist src/web/ui/src/api)
changed() { # HASH_BEFORE PATH...: fail when the run changed the committed generated files
  before=$1
  shift
  if has_git; then
    git diff --exit-code -- "$@" && test -z "$(git status --porcelain -- "$@")"
  else
    echo "no git data: comparing a hash of $* before and after the run"
    test "$(tree_hash "$@")" = "$before" || { echo "FAIL: the run changed $*; regenerate and commit them"; return 1; }
  fi
}

step "format (cargo fmt --all --check; rustfmt.toml)"
cargo fmt --all --check

# One clippy run for the default features. -D warnings fails the run. too_many_lines is only
# force-warned (RUSTFLAGS "-D warnings" would make it an error): the size ratchet judges it and its
# diagnostics are not printed. unwrap_used and expect_used are plain deny lints (Cargo.toml).
step "clippy"
clippy_json=$(mktemp)
rc=0
cargo clippy --locked --all-targets --message-format=json -- -D warnings --force-warn clippy::too_many_lines >"$clippy_json" || rc=$?
python3 tools/size-ratchet.py render <"$clippy_json"
test "$rc" -eq 0
# The workspace, without lw-tls and the features cve and alerts, also type-checks for macOS and
# Windows (docs/design/platform-seam.md section 6). A missing target is red only where the image
# promises it (CI_PORTABLE_REQUIRED), else a counted skip. What is left out here, the GitHub job
# "native" checks on macOS and Windows runners, after the push.
for target in aarch64-apple-darwin x86_64-pc-windows-msvc; do
  step "the workspace compiles for $target (scripts/check-portable.sh)"
  if [ -n "${CI_PORTABLE_REQUIRED:-}" ] || rustup target list --installed 2>/dev/null | grep -qx "$target"; then
    sh scripts/check-portable.sh "$target"
  else
    skip "portable check for $target (the target is not installed)"
  fi
done
step "ak check host"
if [ -n "${CI_TASKS_ON_HOST:-}" ]; then echo "checked on the host before the container started"; else ak_checks; fi
step "scenario tables against tests (tools/check-scenarios.py)"
python3 tools/test_check_scenarios.py
python3 tools/check-scenarios.py
python3 tools/check-thresholds.py --self-test
# Core purity needs no step of its own since W11 (task 0123): the step "clippy" fails on a banned
# method or type of a crate (its clippy.toml), and a core crate cannot import tokio or a higher
# crate at all (its Cargo.toml).
step "commit trailers (ak trailers)"
if [ -n "${CI_TRAILERS_ON_HOST:-}" ]; then
  echo "checked on the host before the container started"
elif has_git; then
  trailers
  skipped=$((skipped + host_skips))
else
  skip "commit trailers (no git data)"
fi
# Hygiene tools (task G3): run when installed, else say so and count it. zizmor runs offline here
# (no token); GitHub CI also runs its online audits.
hygiene() { # tool command...
  tool=$1
  shift
  if command -v "$tool" >/dev/null 2>&1; then "$@"; else skip "$tool not installed"; fi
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
# A green run prints no inclusion graphs: those of the allowed duplicate versions were 1,500 of the
# 2,000 lines of a CI log. A red run checks again with the graphs, and stays red.
deny() { cargo deny --locked check --hide-inclusion-graph || { cargo deny --locked check || true; return 1; }; }
hygiene cargo-deny deny
step "agent hook and script tests (.claude/hooks, scripts/verify-changed.sh)"
sh .claude/hooks/guard.test.sh
sh scripts/verify-changed.test.sh
sh scripts/test-handoff-check.sh
sh scripts/test-decision-log.sh
sh scripts/verify-linkwatch.test.sh
step "release scripts (packaging/publish-release.sh table test)"
sh packaging/publish-release.test.sh
# The test skips its .rpm rows without these tools: count that.
command -v rpmbuild >/dev/null 2>&1 && command -v cpio >/dev/null 2>&1 || skip "rpm rows of the release script test (no rpmbuild or cpio)"
# The agent context budget, doc paths and the file sizes are gates of `ak check host` (task 0327).
step "size ratchet (long functions; AGENTS.md, Size rules)"
python3 tools/size-ratchet.py check <"$clippy_json"
step "tests ($runner)"
tests
# Not in `default-members` (Cargo.toml), so the runs above do not see it.
step "TLS client (lw-tls): clippy and tests"
cargo clippy --locked -p lw-tls --all-targets -- -D warnings
tests -p lw-tls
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
# ARCHITECTURE 3.5 (no ring in the core build) is the gate core-tree of `ak check host`.
step "clippy without extension features"
cargo clippy --locked --all-targets --no-default-features -- -D warnings
# Without test targets no dev-dependency adds a feature: this is the code of the core binary.
step "clippy of the binary without extension features"
cargo clippy --locked -p linkwatch --no-default-features -- -D warnings
step "extension features reach their members (tools/check-features.py)"
python3 tools/check-features.py --self-test
# Each extension feature alone, twice. "-p linkwatch" without test targets checks what
# `cargo build -p linkwatch --no-default-features --features X` compiles: only the root forwards X,
# and no dev-dependency adds a feature. "--all-targets" checks the test code, but it turns X on in
# every member that has it, so it cannot see a missing forward. A forward whose absence still
# compiles (only less code is built) passes both: tools/check-features.py above finds it.
for feature in router-audit cve alerts; do
  step "clippy of the binary with only the feature $feature"
  cargo clippy --locked -p linkwatch --no-default-features --features "$feature" -- -D warnings
  step "clippy of all targets with only the feature $feature"
  cargo clippy --locked --all-targets --no-default-features --features "$feature" -- -D warnings
done
# The feature-less test run needs a second full debug build (the most time and memory of a local
# run); clippy above already type-checks every target without features. GitHub CI always runs
# it; locally only FULL=1 does.
if [ -n "${FULL:-}" ]; then
  step "tests without extension features ($runner)"
  tests --no-default-features
else
  echo "note: tests without extension features run on GitHub CI (FULL=1 runs them here)"
fi
step "API bindings are current"
changed "$bindings_before" src/web/ui/src/api
step "UI: install, type check, build"
npm ci --ignore-scripts --no-audit --no-fund
npm run check
npm run build
step "UI: CSP audit"
# A bare `! grep` does not stop the script under `set -e`; test the result.
if grep -rnE "innerHTML|outerHTML|insertAdjacentHTML|document\.write|eval\(|new Function|style=|\.style\." src/web/ui/src src/web/ui/index.html; then exit 1; fi
step "compiled UI is current"
changed "$ui_before" src/web/ui/dist src/web/ui/src/api
stage_times
if [ "$skipped" -eq 0 ]; then printf '\nci: all checks passed\n'; else printf '\nci: passed with %s skipped gates\n' "$skipped"; fi

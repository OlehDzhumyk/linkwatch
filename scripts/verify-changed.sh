#!/bin/sh
# Clippy (-D warnings) and the tests of the crates that your branch changed, in Docker (also on
# macOS). Short output: the result, the first errors, the path of the full log. Run it before you
# report; full CI stays scripts/ci.sh.
#   sh scripts/verify-changed.sh                # commits since the base, plus uncommitted files
#   sh scripts/verify-changed.sh --base <ref>   # another base
#   sh scripts/verify-changed.sh --plan         # what would be checked, and why; no Docker
#   TARGET_VOLUME=... (default lw-target-ci), JOBS=... (default 2): as scripts/ci.sh
#   IMAGE=...   another image; default the CI image of this repository (task 0484): ci/Containerfile
#               with the Rust pin of rust-toolchain.toml, tag linkwatch-ci:rust<pin>-<hash of its
#               files>, built here when it is missing. The checks run as root in it (the volumes).
# Before any build the rustc of the image must be the pin, else one line `image rustc X, need Y`.
# Each worktree builds into its own folder `wt/<hash of its path>` of that volume (task 0360;
# `tree_key`).
# Cargo compares file times, not contents: in one shared folder a worktree ran the binaries of
# another one and reported a false green. So the first run of a worktree (or of a moved one) builds
# everything. A run removes the folders of the worktrees that `git worktree list` no longer shows.
# So one target volume belongs to one checkout (a clone with its worktrees): a run removes each
# `wt/*` folder that `git worktree list` of this checkout does not show, also the folders of
# another clone. Give a second clone its own TARGET_VOLUME.
# Inside one folder the file times of the host are not used either (task 0366): each source in the
# copy gets the time of the run that first saw its content (`stamp_sources`), so a changed file is
# newer than every earlier build and an unchanged file keeps its time. Runs of one worktree wait
# for each other: a build of older content must not finish after newer content got its time.
# For scripts/ci.sh, with the same folders and times:
#   --tree-key, --live-keys     on the host: the values of VERIFY_CHANGED_TREE and _LIVE
#   --in-tree-target <cmd>...   in the container: run cmd with the build folder of the worktree
#   --stamp-sources             in a copy of the tree: set its file times, before cargo runs
# Exit: 0 passed or no Rust input changed; 1 a check failed; 2 the check could not run; 3 the
# rustc of the image is not the pin of rust-toolchain.toml.
# The base: the older of the merge-bases with origin/master and with master, so commits that are
# only local (also on master itself) are checked. On master, or detached, without origin/master:
# no base holds all committed work, so the whole workspace is checked. The same applies when
# origin/master exists but has no common commit with HEAD here (a shallow clone).
#
# From a changed file to crates (`plan` below):
#   crates/<dir>/**             that crate
#   src/web/ui/**               the crates that include these files (UI_USERS); the whole workspace
#                               when one of these names is not in the workspace (a renamed crate)
#   other src/**, tests/**      the root package linkwatch
#   docs, tasks, scripts, tools, agent and CI files, root *.md    no crate
#   anything else (Cargo.toml, Cargo.lock, clippy.toml, testdata/, examples/, a removed crate,
#   a path nobody listed here)  the whole workspace
# Every crate that depends on a changed crate (also through other crates, dev and optional
# dependencies included) is checked too: a change of a public item or of behaviour breaks the
# build or the tests of its users, and CI would be red where this command was green.
# Clippy runs four times: {all targets, build only} x {default features, no default features}.
# "Build only" (no --all-targets) has no dev-dependency features (`test-util`, `ts`), as cargo build.
# Not run here (scripts/ci.sh does):
#   - clippy with one extension feature alone: --no-default-features --features router-audit, the
#     same with cve, and the same with alerts (each for the binary and for all targets)
#   - the tests with --no-default-features (ci.sh: only with FULL=1); here only clippy sees that code
#   - the tests in another time zone and locale, fmt, the UI build, hygiene tools, ratchets
set -eu
cd "$(dirname "$0")/.."
root=$(pwd -P)

# The prefix keeps these folders apart from the folders of a script without `stamp_sources`: after
# a branch switch its build would be newer than the recorded times (a false green).
tree_key() { printf 'content-times %s' "$1" | git hash-object --stdin | cut -c1-16; }
live_keys() {
  git worktree list --porcelain | sed -n 's/^worktree //p' | while IFS= read -r dir; do
    if cd "$dir" 2>/dev/null; then tree_key "$(pwd -P)"; fi
  done | tr '\n' ' '
}

use_tree_target() {
  [ -n "${VERIFY_CHANGED_TREE:-}" ] || return 0
  trees=$CARGO_TARGET_DIR/wt
  export CARGO_TARGET_DIR="$trees/$VERIFY_CHANGED_TREE"
  mkdir -p "$CARGO_TARGET_DIR"
  exec 9<"$CARGO_TARGET_DIR"
  flock 9 # held until the run ends: no other run builds here or removes this folder
  for dir in "$trees"/*; do
    case " $VERIFY_CHANGED_LIVE " in *" ${dir##*/} "*) continue ;; esac
    flock -n -x "$dir" rm -rf "$dir" || true # in use: the next run removes it
  done
}

# Cargo rebuilds a crate when a source is newer than its last build. Give the files of the current
# directory times that follow their content; the record stays in the build folder.
stamp_sources() {
  mkdir -p "${CARGO_TARGET_DIR:=target}"
  python3 -I - "$CARGO_TARGET_DIR/source-times.json" <<'EOF'
import hashlib, json, os, sys, time

store = sys.argv[1]
try:
    with open(store) as f:
        old = json.load(f)
except (OSError, ValueError):
    old = {}  # no record: every file counts as changed
now, new = time.time_ns(), {}
for top, dirs, files in os.walk("."):
    if top == ".":
        dirs[:] = [d for d in dirs if d not in (".git", "target", "node_modules")]
    for path in (os.path.join(top, name) for name in files):
        if os.path.islink(path):
            continue  # cargo reads the time of the target, which the walk stamps itself
        with open(path, "rb") as f:
            digest = hashlib.sha256(f.read()).hexdigest()
        seen = old.get(path)
        when = seen[1] if seen and seen[0] == digest else now
        new[path] = [digest, when]
        os.utime(path, ns=(when, when))
with open(store + ".new", "w") as f:
    json.dump(new, f)
os.replace(store + ".new", store)
EOF
}

case "${1:-}" in
  --tree-key) tree_key "$root"; exit 0 ;;
  --live-keys) live_keys; exit 0 ;;
  --in-tree-target) shift; use_tree_target; exec "$@" ;;
  --stamp-sources) stamp_sources; exit 0 ;;
esac

# In the container: check a copy of the tree. The arguments are the cargo package selection.
if [ "${1:-}" = "--in-container" ]; then
  shift
  use_tree_target
  # The same fixed path as scripts/ci.sh: test binaries hold the path of the source tree.
  # The two variables are for the tests only; docker does not pass them into the container.
  repo=${VERIFY_CHANGED_REPO:-/repo} work=${VERIFY_CHANGED_WORK:-/tmp/linkwatch-ci}
  rm -rf "$work" && mkdir "$work"
  # The status of a pipe is the one of its last command: a file tells that the first tar failed.
  copy_failed=$work.copy-failed
  rm -f "$copy_failed"
  { tar -C "$repo" --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . || : >"$copy_failed"; } |
    tar -C "$work" -xf -
  if [ -e "$copy_failed" ]; then
    rm -f "$copy_failed"
    echo "the copy of the source tree failed (tar); no check ran" >&2
    exit 2
  fi
  cd "$work"
  if [ -f .git ]; then rm -f .git; fi
  stamp_sources
  export RUSTFLAGS="-D warnings" CARGO_TERM_COLOR=never PROPTEST_RNG_SEED="${PROPTEST_RNG_SEED:-20261130}"
  failed=0
  phase() { # name command...: every phase runs, so one report names every failure
    name=$1
    shift
    printf '@@verify begin %s\n' "$name"
    rc=0
    "$@" || rc=$?
    printf '\n@@verify end %s %s\n' "$name" "$rc"
    [ "$rc" -eq 0 ] || failed=1
  }
  phase clippy cargo clippy --locked --keep-going --all-targets "$@" -- -D warnings
  phase clippy-build cargo clippy --locked --keep-going "$@" -- -D warnings
  phase clippy-no-default cargo clippy --locked --keep-going --all-targets --no-default-features "$@" -- -D warnings
  phase clippy-no-default-build cargo clippy --locked --keep-going --no-default-features "$@" -- -D warnings
  phase tests cargo test --locked --no-fail-fast "$@"
  exit "$failed"
fi

die() { echo "verify-changed: FAIL: $*" >&2; exit 2; }
usage="usage: verify-changed.sh [--base <ref>] [--plan]"
base_ref="" plan_only=0
while [ $# -gt 0 ]; do
  case "$1" in
    --base) [ $# -ge 2 ] || die "$usage"; base_ref=$2; shift ;;
    --plan) plan_only=1 ;;
    *) die "$usage" ;;
  esac
  shift
done

# Sets base and used. Empty base: nothing to compare with, so the whole workspace is checked.
find_base() {
  base="" used=""
  if [ -n "$base_ref" ]; then
    base=$(git merge-base "$base_ref" HEAD 2>/dev/null) || die "no common commit with $base_ref"
    used=$base_ref
    return 0
  fi
  for ref in origin/master master; do
    if ! found=$(git merge-base "$ref" HEAD 2>/dev/null); then
      # origin/master without a common commit (a shallow clone): master alone hides local commits.
      if [ "$ref" = origin/master ] && git rev-parse -q --verify "$ref" >/dev/null; then return 0; fi
      continue
    fi
    if [ -z "$base" ]; then
      base=$found used=$ref
      continue
    fi
    older=$(git merge-base "$base" "$found") || { base="" used=""; return 0; } # which is older: unknown
    [ "$older" = "$base" ] || used=$ref
    base=$older
  done
  # Without origin/master, master (or a detached HEAD) is its own merge-base: commits would be unseen.
  git rev-parse -q --verify origin/master >/dev/null && return 0
  case "$(git symbolic-ref -q --short HEAD || true)" in master | "") base="" used="" ;; esac
}

tmp=$(mktemp -d "${TMPDIR:-/tmp}/verify-changed.XXXXXX") || die "mktemp"
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM

git rev-parse --git-dir >/dev/null 2>&1 || die "no git data in $root"
find_base
if [ -n "$base" ]; then
  git -c core.quotepath=false diff --name-only --no-renames "$base" >"$tmp/files" || die "git diff"
  git -c core.quotepath=false ls-files --others --exclude-standard >>"$tmp/files" || die "git ls-files"
else
  echo "(no base that holds all committed work)" >"$tmp/files"
fi
cargo metadata --no-deps --offline --format-version 1 >"$tmp/metadata" 2>"$tmp/err" ||
  die "cargo metadata: $(head -n 5 "$tmp/err")"

# Writes the cargo selection to $tmp/select (empty: nothing to check) and prints the reasons.
plan() {
  python3 -I - "$tmp/metadata" "$tmp/files" "$tmp/select" <<'EOF'
import json, os, sys

NO_CRATE_DIRS = ("docs/", "tasks/", "scripts/", "tools/", "ops/", "deploy/", "ci/", ".claude/", ".github/")
NO_CRATE_FILES = (".gitignore", ".gitattributes", ".worktreeinclude", ".agent-kit.toml",
                  "ratchet-baseline.toml", "_typos.toml")
# The crates with an `include_str!` of a UI file; verify-changed.test.sh compares the list with the code.
UI_USERS = ("lw-core", "lw-support-report", "lw-web")

meta_path, files_path, out_path = sys.argv[1:]
with open(meta_path) as f:
    meta = json.load(f)
top = meta["workspace_root"]
dirs, users = {}, {}
for p in meta["packages"]:
    dirs[os.path.relpath(os.path.dirname(p["manifest_path"]), top)] = p["name"]
for p in meta["packages"]:
    for d in p["dependencies"]:
        users.setdefault(d["name"], set()).add(p["name"])
names = set(dirs.values())


def crates_of(path):
    """The crates a file belongs to: a list (maybe empty), or None for the whole workspace."""
    parts = path.split("/")
    if parts[0] == "crates" and len(parts) > 2:
        name = dirs.get("/".join(parts[:2]))
        return [name] if name else None
    if path.startswith("src/web/ui/"):
        return list(UI_USERS) if names.issuperset(UI_USERS) else None
    if path.startswith(("src/", "tests/")):
        return [dirs["."]] if "." in dirs else None
    if path.startswith(NO_CRATE_DIRS) or path in NO_CRATE_FILES or ("/" not in path and path.endswith(".md")):
        return []
    return None


with open(files_path) as f:
    files = sorted({line for line in f.read().splitlines() if line})
changed, whole = {}, []
for path in files:
    found = crates_of(path)
    if found is None:
        whole.append(path)
        continue
    for name in found:
        changed.setdefault(name, path)

selected, queue = set(changed), list(changed)
while queue:
    for user in users.get(queue.pop(), ()):
        if user in names and user not in selected:
            selected.add(user)
            queue.append(user)

print(f"changed files: {len(files)}")
if whole:
    more = f" and {len(whole) - 3} more" if len(whole) > 3 else ""
    print(f"scope: whole workspace, because of: {', '.join(whole[:3])}{more}")
    select = ["--workspace"]
elif selected:
    print("scope: " + str(len(selected)) + " crates")
    print("  changed: " + ", ".join(f"{n} ({changed[n]})" for n in sorted(changed)))
    print("  dependents: " + (", ".join(sorted(selected - set(changed))) or "none"))
    select = [a for n in sorted(selected) for a in ("-p", n)]
else:
    print("scope: nothing (no changed file is an input of a crate)")
    select = []
with open(out_path, "w") as f:
    f.write(" ".join(select))
EOF
}

if [ -n "$base" ]; then echo "base: $(git rev-parse --short "$base") (merge-base with $used)"; fi
plan || die "could not map the changed files to crates"
select=$(cat "$tmp/select")
[ "$plan_only" = 0 ] || exit 0
if [ -z "$select" ]; then
  echo "verify-changed: ok, nothing to compile or test (this is not full CI)"
  exit 0
fi

live=$(live_keys)
command -v ak >/dev/null 2>&1 || die "ak not found (it limits the heavy jobs: ak heavy)"
pin=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml 2>/dev/null) || true
[ -n "$pin" ] || die "no channel in rust-toolchain.toml (the one Rust pin)"
image=${IMAGE:-}
if [ -z "$image" ]; then
  # The files of the image: the Containerfile and the files it names (`# ak-ci-files:`).
  files="ci/Containerfile $(sed -n 's/^# ak-ci-files://p' ci/Containerfile 2>/dev/null)"
  # $files is a list of paths without spaces: it must split into words.
  # shellcheck disable=SC2086
  hash=$(cat $files | git hash-object --stdin | cut -c1-12) || die "cannot read the files of ci/Containerfile"
  image="linkwatch-ci:rust$pin-$hash"
  if ! docker image inspect "$image" >/dev/null 2>&1; then
    echo "building the CI image $image (once) after a free 'ak heavy' slot"
    mkdir "$tmp/context"
    # shellcheck disable=SC2086
    for f in $files; do mkdir -p "$tmp/context/$(dirname "$f")" && cp "$f" "$tmp/context/$f"; done
    ak heavy run -- docker build --build-arg "RUST_CHANNEL=$pin" -t "$image" -f "$tmp/context/ci/Containerfile" "$tmp/context" \
      >"$tmp/build" 2>&1 || die "the build of $image failed: $(tail -n 5 "$tmp/build")"
  fi
fi
# Outside the tree: no rust-toolchain.toml makes rustup choose (or download) another toolchain.
found=$(docker run --rm --user 0 "$image" sh -c 'cd / && rustc --version' 2>&1) || die "cannot run rustc in $image: $found"
found=$(printf '%s\n' "$found" | awk '/^rustc / { print $2; exit }')
if [ "$found" != "$pin" ]; then
  echo "image rustc ${found:-unknown}, need $pin" >&2
  exit 3
fi
log=$(mktemp "${TMPDIR:-/tmp}/verify-changed-log.XXXXXX") || die "mktemp"
echo "running in Docker after a free 'ak heavy' slot; full log: $log"
start=$(date +%s)
rc=0
# $select is a list of cargo flags and crate names: it must split into words.
# shellcheck disable=SC2086
# Root in the image: the volumes belong to root. The registry is the one of $CARGO_HOME there.
ak heavy run -- docker run --rm --user 0 -v "$root:/repo:ro" -v "${TARGET_VOLUME:-lw-target-ci}:/target" \
  -v lw-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="${JOBS:-2}" \
  -e VERIFY_CHANGED_TREE="$(tree_key "$root")" -e VERIFY_CHANGED_LIVE="$live" \
  "$image" sh /repo/scripts/verify-changed.sh --in-container $select >"$log" 2>&1 || rc=$?
took=$(($(date +%s) - start))

phase_rc() { sed -n "s/^@@verify end $1 //p" "$log" | tail -n 1; }

# The first error blocks of one phase, at most $2 lines. A block ends at an empty line.
first_errors() {
  awk -v phase="$1" -v limit="$2" '
    $1 == "@@verify" { inside = ($2 == "begin" && $3 == phase); block = 0; next }
    !inside || shown >= limit { next }
    /^$/ || /^ +(Running|Compiling|Checking|Finished|Doc-tests) / || /^warning: build failed/ { block = 0; next }
    /^(error|warning)(\[|:)/ || /^---- .* stdout ----$/ || /panicked at / { if (!block) block = 12 }
    /^test .* FAILED$/ { print "  " $0; shown++; next }
    block > 0 { print "  " $0; shown++; block-- }
  ' "$log"
}

phases="clippy clippy-build clippy-no-default clippy-no-default-build tests"
for name in $phases; do
  [ -n "$(phase_rc "$name")" ] && continue
  echo "verify-changed: FAIL: the checks did not finish (exit $rc after $took s). Last lines:"
  tail -n 15 "$log"
  echo "full log: $log"
  exit 2
done
# The first failed phase shows more; the others often repeat its errors.
failed=0 lines=30
for name in $phases; do
  code=$(phase_rc "$name")
  if [ "$code" = 0 ]; then
    echo "$name: ok"
    continue
  fi
  failed=1
  echo "$name: FAILED (exit $code). First errors:"
  first_errors "$name" "$lines"
  lines=8
done
passed=$(sed -n 's/^test result: [A-Za-z]*\. \([0-9]*\) passed.*/\1/p' "$log" | awk '{ n += $1 } END { print n + 0 }')
echo "tests passed: $passed"
if [ "$failed" = 0 ] && [ "$rc" = 0 ]; then
  echo "verify-changed: ok in $took s (this is not full CI); full log: $log"
  exit 0
fi
echo "verify-changed: FAIL in $took s; full log: $log"
exit 1

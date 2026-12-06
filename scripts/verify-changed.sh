#!/bin/sh
# Clippy (-D warnings) and the tests of the crates that your branch changed, in Docker (also on
# macOS). Short output: the result, the first errors, the path of the full log. Run it before you
# report; full CI stays scripts/ci.sh.
#   sh scripts/verify-changed.sh                # commits since the base, plus uncommitted files
#   sh scripts/verify-changed.sh --base <ref>   # another base
#   sh scripts/verify-changed.sh --plan         # what would be checked, and why; no Docker
#   TARGET_VOLUME=... (default lw-target-ci), IMAGE=..., JOBS=... (default 2): as scripts/ci.sh
# Exit: 0 passed or no Rust input changed; 1 a check failed; 2 the check could not run.
# The base: the merge-base with origin/master or master, whichever is nearer to HEAD.
#
# From a changed file to crates (`plan` below):
#   crates/<dir>/**             that crate
#   src/web/ui/**               lw-web, lw-support-report (they include these files)
#   other src/**, tests/**      the root package linkwatch
#   docs, tasks, scripts, tools, agent and CI files, root *.md    no crate
#   anything else (Cargo.toml, Cargo.lock, clippy.toml, testdata/, examples/, a removed crate,
#   a path nobody listed here)  the whole workspace
# Every crate that depends on a changed crate (also through other crates, dev and optional
# dependencies included) is checked too: a change of a public item or of behaviour breaks the
# build or the tests of its users, and CI would be red where this command was green.
# Not run here (full CI does): fmt, the feature sets, the other time zone, UI, hygiene, ratchets.
set -eu
cd "$(dirname "$0")/.."
root=$(pwd -P)

# In the container: check a copy of the tree. The arguments are the cargo package selection.
if [ "${1:-}" = "--in-container" ]; then
  shift
  # The same fixed path as scripts/ci.sh: test binaries hold the path of the source tree.
  work=/tmp/linkwatch-ci
  rm -rf "$work" && mkdir "$work"
  tar -C /repo --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . | tar -C "$work" -xf -
  cd "$work"
  if [ -f .git ]; then rm -f .git; fi
  export RUSTFLAGS="-D warnings" CARGO_TERM_COLOR=never PROPTEST_RNG_SEED="${PROPTEST_RNG_SEED:-20261130}"
  failed=0
  phase() { # name command...: both phases run, so one report names every failure
    name=$1
    shift
    printf '@@verify begin %s\n' "$name"
    rc=0
    "$@" || rc=$?
    printf '\n@@verify end %s %s\n' "$name" "$rc"
    [ "$rc" -eq 0 ] || failed=1
  }
  phase clippy cargo clippy --locked --keep-going --all-targets "$@" -- -D warnings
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
    found=$(git merge-base "$ref" HEAD 2>/dev/null) || continue
    if [ -z "$base" ] || git merge-base --is-ancestor "$base" "$found"; then base=$found used=$ref; fi
  done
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
  echo "(no origin/master or master)" >"$tmp/files"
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
UI_USERS = ("lw-web", "lw-support-report")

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
        return [n for n in UI_USERS if n in names] or None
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

command -v ak >/dev/null 2>&1 || die "ak not found (it limits the heavy jobs: ak heavy)"
log=$(mktemp "${TMPDIR:-/tmp}/verify-changed-log.XXXXXX") || die "mktemp"
echo "running in Docker after a free 'ak heavy' slot; full log: $log"
start=$(date +%s)
rc=0
# $select is a list of cargo flags and crate names: it must split into words.
# shellcheck disable=SC2086
ak heavy run -- docker run --rm -v "$root:/repo:ro" -v "${TARGET_VOLUME:-lw-target-ci}:/target" \
  -v lw-cargo:/root/.cargo/registry -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="${JOBS:-2}" \
  "${IMAGE:-deskd-dev-check:latest}" sh /repo/scripts/verify-changed.sh --in-container $select >"$log" 2>&1 || rc=$?
took=$(($(date +%s) - start))

phase_rc() { sed -n "s/^@@verify end $1 //p" "$log" | tail -n 1; }

# The first error blocks of one phase, at most 30 lines. A block ends at an empty line.
first_errors() {
  awk -v phase="$1" '
    $1 == "@@verify" { inside = ($2 == "begin" && $3 == phase); block = 0; next }
    !inside || shown >= 30 { next }
    /^$/ || /^ +(Running|Compiling|Checking|Finished|Doc-tests) / || /^warning: build failed/ { block = 0; next }
    /^(error|warning)(\[|:)/ || /^---- .* stdout ----$/ || /panicked at / { if (!block) block = 12 }
    /^test .* FAILED$/ { print "  " $0; shown++; next }
    block > 0 { print "  " $0; shown++; block-- }
  ' "$log"
}

clippy=$(phase_rc clippy)
tests=$(phase_rc tests)
if [ -z "$clippy" ] || [ -z "$tests" ]; then
  echo "verify-changed: FAIL: the checks did not finish (exit $rc after $took s). Last lines:"
  tail -n 15 "$log"
  echo "full log: $log"
  exit 2
fi
for name in clippy tests; do
  if [ "$name" = clippy ]; then code=$clippy; else code=$tests; fi
  if [ "$code" = 0 ]; then
    echo "$name: ok"
  else
    echo "$name: FAILED (exit $code). First errors:"
    first_errors "$name"
  fi
done
passed=$(sed -n 's/^test result: [A-Za-z]*\. \([0-9]*\) passed.*/\1/p' "$log" | awk '{ n += $1 } END { print n + 0 }')
echo "tests passed: $passed"
if [ "$clippy" = 0 ] && [ "$tests" = 0 ] && [ "$rc" = 0 ]; then
  echo "verify-changed: ok in $took s (this is not full CI); full log: $log"
  exit 0
fi
echo "verify-changed: FAIL in $took s; full log: $log"
exit 1

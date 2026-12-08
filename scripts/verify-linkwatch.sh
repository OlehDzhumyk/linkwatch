#!/bin/sh
# Run the built daemon on a fake config in local Docker, check the live API and one report against
# exact expected values, and print one result line (task 0278; skill .claude/skills/verify-linkwatch).
#   sh scripts/verify-linkwatch.sh                    # build, run, compare
#   sh scripts/verify-linkwatch.sh --compare EXPECT DIR  # only the compare step, on saved evidence
# Inputs: testdata/verify-linkwatch/linkwatch.toml (fake config) and expect.tsv (expected values).
# Evidence (API answers, reports, logs, the commit): a new folder under <git common dir>/verify-linkwatch/,
# outside the tree; VERIFY_LINKWATCH_OUT=<dir> names another folder.
# Docker: only volume lw-target-local (the build, in the folder of this worktree as in
# scripts/verify-changed.sh, tasks 0360 and 0366), the shared cargo registry lw-cargo, and two
# containers of its own (lw-verify-linkwatch-build-<pid>, lw-verify-linkwatch-run-<pid>). The run
# container has no network (--network none); NET_ADMIN there adds only the interface dummy0 of the
# fake config, inside that container. The build and the run each wait for a slot of `ak heavy`.
# The build copies the working tree as it is (uncommitted files too); the result line names the commit.
# Exit: 0 passed; 1 linkwatch gave a wrong value or misbehaved (no start, no answer, no stop);
# 2 the check could not run (no Docker or ak, build failed, bad expect file).
set -eu

volume=lw-target-local
image=${IMAGE:-deskd-dev-check:latest}
data_rel=testdata/verify-linkwatch
# Seconds. The API must answer within API_WAIT_S of the start; the dummy0 path must have MIN_TICKS
# ticks within TICKS_WAIT_S (the live verdict is "unknown" for the first ticks, before the
# debounce of 3 s); the daemon must stop within STOP_WAIT_S of SIGTERM. RUN_LIMIT_S ends the whole
# run container, so nothing hangs.
API_WAIT_S=20 MIN_TICKS=25 TICKS_WAIT_S=60 STOP_WAIT_S=15 RUN_LIMIT_S=180

# The compare step: every row of EXPECT against the evidence in DIR. Prints one line per failed row
# and a count; exit 0 all equal, 1 a value differs or a file is missing, 2 a bad row.
compare() { # EXPECT DIR
  python3 -I - "$1" "$2" <<'EOF'
import json, os, re, sys

expect_path, ev = sys.argv[1:]
MISSING = object()


def load(name, cache={}):
    if name not in cache:
        path = os.path.join(ev, name)
        try:
            with open(path, encoding="utf-8") as f:
                text = f.read()
            cache[name] = json.loads(text) if name.endswith(".json") else text.splitlines()
        except (OSError, ValueError) as e:
            cache[name] = e
    return cache[name]


def pick(doc, path):
    """A dotted path: map keys, or list indexes as numbers. MISSING when a step is absent."""
    if path.startswith("line:"):
        n = int(path[5:])
        return doc[n - 1] if 0 < n <= len(doc) else MISSING
    for step in path.split("."):
        if isinstance(doc, list) and step.isdigit() and int(step) < len(doc):
            doc = doc[int(step)]
        elif isinstance(doc, dict) and step in doc:
            doc = doc[step]
        else:
            return MISSING
    return doc


def canon(value):
    """Exact JSON equality: true is not 1, and 1 is not 1.0 (Python's == says both are equal)."""
    return json.dumps(value, sort_keys=True)


def fill(template, args_file):
    """A text: value with {name} replaced by verdict_args.name of args_file."""
    args = load(args_file)
    if isinstance(args, Exception):
        return None, f"cannot read {args_file}: {args}"
    args = args.get("verdict_args", {}) if isinstance(args, dict) else {}
    lost = [n for n in re.findall(r"\{(\w+)\}", template) if n not in args]
    if lost:
        return None, f"{args_file} has no verdict_args.{lost[0]}"
    return re.sub(r"\{(\w+)\}", lambda m: str(args[m.group(1)]), template), None


rows = failed = 0
with open(expect_path, encoding="utf-8") as f:
    lines = f.read().splitlines()
for no, line in enumerate(lines, 1):
    if not line.strip() or line.startswith("#"):
        continue
    parts = line.split("\t")
    if len(parts) != 3:
        print(f"verify-linkwatch: bad row {no} of {expect_path}: want 3 tab-separated fields")
        sys.exit(2)
    name, path, want_text = parts
    rows += 1
    doc = load(name)
    if isinstance(doc, Exception):
        print(f"FAIL {name}: cannot read: {doc}")
        failed += 1
        continue
    if want_text.startswith("text:"):
        # The args of a Markdown report come from the JSON report of the same name.
        want, err = fill(want_text[5:], re.sub(r"\.md$", ".json", name))
    else:
        try:
            want, err = json.loads(want_text), None
        except ValueError:
            print(f"verify-linkwatch: bad row {no} of {expect_path}: the value is not JSON and has no text: prefix")
            sys.exit(2)
    got = pick(doc, path)
    if err is not None:
        print(f"FAIL {name} {path}: {err}")
        failed += 1
    elif got is MISSING:
        print(f"FAIL {name} {path}: missing, want {json.dumps(want, ensure_ascii=False)}")
        failed += 1
    elif canon(got) != canon(want):
        print(f"FAIL {name} {path}: want {json.dumps(want, ensure_ascii=False)}, got {json.dumps(got, ensure_ascii=False)}")
        failed += 1
if rows == 0:
    print(f"verify-linkwatch: no rows in {expect_path}")
    sys.exit(2)
print(f"compare: {rows} values, {failed} wrong")
sys.exit(1 if failed else 0)
EOF
}

# In the build container (inside `verify-changed.sh --in-tree-target`, so CARGO_TARGET_DIR is the
# folder of this worktree and is locked): build the binary from a copy of the tree, as ci.sh does.
in_build() { # EVIDENCE
  work=/tmp/linkwatch-ci # the path of ci.sh and verify-changed.sh: the same warm build
  rm -rf "$work" && mkdir "$work"
  tar -C /repo --exclude=./target --exclude=./node_modules --exclude=./.idea -cf - . | tar -C "$work" -xf -
  cd "$work"
  if [ -f .git ]; then rm -f .git; fi
  sh scripts/verify-changed.sh --stamp-sources
  RUSTFLAGS="-D warnings" cargo build --locked --bin linkwatch
  bin=$CARGO_TARGET_DIR/debug/linkwatch
  # The run container checks this hash: it must run the binary of this build, not a later one.
  echo "$bin $(sha256sum "$bin" | cut -c1-64)" >"$1/binary.txt"
}

# In the run container (no network): start the daemon, read the API, stop it, make the reports.
in_run() { # EVIDENCE
  out=$1
  fail() { echo "verify-linkwatch: FAIL: $*"; exit 1; }
  read -r bin want <"$out/binary.txt"
  [ "$(sha256sum "$bin" | cut -c1-64)" = "$want" ] || fail "the binary changed after this build (another build of this worktree?)"
  { ip link add dummy0 type dummy && ip addr add 192.0.2.2/24 dev dummy0 && ip link set dummy0 up &&
    ip route add default via 192.0.2.1 dev dummy0; } || fail "cannot add the interface dummy0 (no NET_ADMIN?)"
  cfg=/repo/$data_rel/linkwatch.toml data=/tmp/lw-data api=http://127.0.0.1:8080/api
  mkdir -p "$data"
  NO_COLOR=1 "$bin" -c "$cfg" --data-dir "$data" run >"$out/daemon.log" 2>&1 &
  pid=$!
  waited=0
  until curl -sf "$api/status" >/dev/null 2>&1; do
    kill -0 "$pid" 2>/dev/null || fail "the daemon exited at start: $(tail -n 1 "$out/daemon.log")"
    [ "$waited" -lt "$API_WAIT_S" ] || fail "the API did not answer within $API_WAIT_S s"
    sleep 1
    waited=$((waited + 1))
  done
  waited=0
  until [ "$(curl -sf "$api/status" | jq '.ifaces.dummy0.ticks // 0' 2>/dev/null || echo 0)" -ge "$MIN_TICKS" ]; do
    kill -0 "$pid" 2>/dev/null || fail "the daemon exited: $(tail -n 1 "$out/daemon.log")"
    [ "$waited" -lt "$TICKS_WAIT_S" ] || fail "dummy0 had fewer than $MIN_TICKS ticks after $TICKS_WAIT_S s"
    sleep 1
    waited=$((waited + 1))
  done
  curl -sf "$api/status" >"$out/status.json" || fail "GET /api/status failed"
  curl -sf "$api/report" >"$out/report.json" || fail "GET /api/report failed"
  kill -TERM "$pid"
  waited=0
  while kill -0 "$pid" 2>/dev/null; do
    [ "$waited" -lt "$STOP_WAIT_S" ] || fail "the daemon did not stop within $STOP_WAIT_S s of SIGTERM"
    sleep 1
    waited=$((waited + 1))
  done
  wait "$pid" || fail "the daemon exited with an error after SIGTERM: $(tail -n 1 "$out/daemon.log")"
  "$bin" -c "$cfg" --data-dir "$data" analyze --json >"$out/analyze.json" || fail "analyze --json failed"
  "$bin" -c "$cfg" --data-dir "$data" analyze >"$out/analyze.md" || fail "analyze failed"
}

case "${1:-}" in
  --compare) [ $# -eq 3 ] || { echo "usage: verify-linkwatch.sh --compare EXPECT DIR"; exit 2; }; compare "$2" "$3"; exit ;;
  --in-build) in_build "$2"; exit ;;
  --in-run) in_run "$2"; exit ;;
  "") ;;
  *) echo "usage: verify-linkwatch.sh [--compare EXPECT DIR]"; exit 2 ;;
esac

cd "$(dirname "$0")/.."
root=$(pwd -P)
die() { echo "verify-linkwatch: FAIL: $*"; exit 2; }
command -v docker >/dev/null 2>&1 || die "docker not found"
command -v ak >/dev/null 2>&1 || die "ak not found (it limits the heavy jobs: ak heavy)"
commit=$(git rev-parse --short HEAD)
if [ -n "$(git status --porcelain --untracked-files=normal)" ]; then commit="$commit+uncommitted"; fi
out=${VERIFY_LINKWATCH_OUT:-$(cd "$(git rev-parse --git-common-dir)" && pwd -P)/verify-linkwatch/$(date -u +%Y%m%dT%H%M%SZ)-${commit%%+*}}
mkdir -p "$out"
echo "$commit" >"$out/commit.txt"
build=lw-verify-linkwatch-build-$$ run=lw-verify-linkwatch-run-$$
# Only the two containers of this run are removed, also after Ctrl-C.
trap 'docker rm -f "$build" "$run" >/dev/null 2>&1 || true' EXIT
trap 'exit 130' INT TERM

echo "verify-linkwatch: building $commit in Docker (volume $volume); evidence: $out"
ak heavy run -- docker run --rm --name "$build" -v "$root:/repo:ro" -v "$out:/evidence" -v "$volume:/target" \
  -v lw-cargo:/root/.cargo/registry -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="${JOBS:-2}" \
  -e VERIFY_CHANGED_TREE="$(sh scripts/verify-changed.sh --tree-key)" -e VERIFY_CHANGED_LIVE="$(sh scripts/verify-changed.sh --live-keys)" \
  "$image" sh /repo/scripts/verify-changed.sh --in-tree-target sh /repo/scripts/verify-linkwatch.sh --in-build /evidence \
  >"$out/build.log" 2>&1 || { tail -n 15 "$out/build.log"; die "the build failed; log: $out/build.log"; }

echo "verify-linkwatch: running the daemon (about 30 s)"
rc=0
ak heavy run -- docker run --rm --name "$run" --network none --cap-add NET_ADMIN --hostname verify-linkwatch \
  -v "$root:/repo:ro" -v "$out:/evidence" -v "$volume:/target:ro" "$image" \
  timeout "$RUN_LIMIT_S" sh /repo/scripts/verify-linkwatch.sh --in-run /evidence >"$out/run.log" 2>&1 || rc=$?
if [ "$rc" -ne 0 ]; then
  reason=$(grep '^verify-linkwatch: FAIL' "$out/run.log" | tail -n 1)
  [ "$rc" -ne 124 ] || reason="verify-linkwatch: FAIL: the run took more than $RUN_LIMIT_S s"
  echo "${reason:-verify-linkwatch: FAIL: the run container ended with exit $rc; log: $out/run.log}"
  echo "verify-linkwatch: FAIL on $commit; evidence: $out"
  exit 1
fi

rc=0
compare "$data_rel/expect.tsv" "$out" >"$out/compare.txt" || rc=$?
cat "$out/compare.txt"
case "$rc" in
  0) echo "verify-linkwatch: ok on $commit; evidence: $out" ;;
  1) echo "verify-linkwatch: FAIL on $commit: a wrong value; evidence: $out" ;;
  *) echo "verify-linkwatch: FAIL: the compare step could not run; evidence: $out" ;;
esac
exit "$rc"

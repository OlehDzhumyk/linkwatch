#!/bin/sh
# Tests of scripts/verify-changed.sh: sh scripts/verify-changed.test.sh
# A small workspace in a temporary git repository stands for the project: the mapping from changed
# files to crates runs for real (cargo metadata, no build); stubs of `ak` and `docker` give the
# output of the container, so the summary and the exit code are tested without Docker. The last part
# runs the container path itself with a stub `cargo`, so the cargo command lines are tested; its
# end runs the real `cargo test` into a build folder that stays between runs.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/verify-changed-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
# A git hook sets GIT_DIR and friends; the repository below must not touch the real one.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR
# CI sets these for its own build; the test must not write into that build folder.
unset CARGO_TARGET_DIR VERIFY_CHANGED_TREE VERIFY_CHANGED_LIVE
export TMPDIR="$tmp"
w=$tmp/ws
failed=0

crate() { # dir name [dependency lines]
  mkdir -p "$w/$1/src"
  : >"$w/$1/src/lib.rs"
  printf '[package]\nname = "%s"\nversion = "0.0.0"\nedition = "2021"\n%b' "$2" "${3:-}" >"$w/$1/Cargo.toml"
}
crate . linkwatch '[workspace]\nmembers = ["crates/*"]\n[dependencies]\ntop = { path = "crates/top" }\nlw-web = { path = "crates/lw-web" }\n'
crate crates/base base
crate crates/mid mid '[dependencies]\nbase = { path = "../base" }\n'
crate crates/top top '[dev-dependencies]\nmid = { path = "../mid" }\n'
crate crates/alone alone
crate crates/lw-core lw-core
crate crates/lw-support-report lw-support-report
crate crates/lw-web lw-web '[dependencies]\nlw-support-report = { path = "../lw-support-report", optional = true }\n'
mkdir -p "$w/scripts" "$w/docs" "$w/src/web/ui" "$w/tests" "$w/testdata" "$w/ci"
cp "$here/verify-changed.sh" "$w/scripts/"
# The pin of the test workspace is the rustc of this host, so the real cargo below needs no other
# toolchain. Outside a project folder: no rust-toolchain.toml chooses it.
pin=$(cd / && rustc --version | awk '{print $2}')
printf '[toolchain]\nchannel = "%s"\ncomponents = ["rustfmt", "clippy"]\n' "$pin" >"$w/rust-toolchain.toml"
printf '# ak-ci-files: scripts/verify-changed.sh\nFROM scratch\n' >"$w/ci/Containerfile"
: >"$w/Cargo.lock"
g() { git -C "$w" -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null -c commit.gpgsign=false "$@"; }
g init -q -b master
g add -A
g commit -q -m base
g switch -q -c work

reset() { g reset -q --hard master && g clean -q -fd; }
touch_file() { # path: change it with a comment that its format allows
  mkdir -p "$w/$(dirname "$1")"
  case "$1" in *.rs) echo "// x" >>"$w/$1" ;; *) echo "# x" >>"$w/$1" ;; esac
}

expect() { # name, expected exit, text that the output must hold...
  name=$1 want=$2
  shift 2
  for text in "$@"; do
    if [ "$rc" != "$want" ] || ! printf '%s\n' "$out" | grep -qF -- "$text"; then
      printf 'FAIL: %s (exit %s, want %s, and the text: %s)\n%s\n' "$name" "$rc" "$want" "$text" "$out"
      failed=1
      return 0
    fi
  done
  printf 'ok: %s\n' "$name"
}
run() { rc=0; out=$(sh "$w/scripts/verify-changed.sh" "$@" 2>&1) || rc=$?; }
run_default() { rc=0; out=$(env -u IMAGE sh "$w/scripts/verify-changed.sh" 2>&1) || rc=$?; } # no IMAGE

plan_case() { # changed file, text...
  file=$1
  shift
  reset
  touch_file "$file"
  run --plan
  expect "plan: $file" 0 "$@"
}
plan_case crates/base/src/lib.rs "scope: 4 crates" "changed: base " "dependents: linkwatch, mid, top"
plan_case crates/alone/src/new.rs "scope: 1 crates" "dependents: none"
plan_case src/main.rs "changed: linkwatch (src/main.rs)"
plan_case tests/layers.rs "changed: linkwatch (tests/layers.rs)"
plan_case src/web/ui/a.ts "changed: lw-core (src/web/ui/a.ts), lw-support-report (src/web/ui/a.ts), lw-web"
plan_case "crates/alone/src/a b.rs" "scope: 1 crates" "changed: alone (crates/alone/src/a b.rs)"
plan_case Cargo.lock "scope: whole workspace, because of: Cargo.lock"
plan_case Cargo.toml "scope: whole workspace, because of: Cargo.toml"
plan_case testdata/s.json "scope: whole workspace"
plan_case something-new.cfg "scope: whole workspace"
plan_case docs/a.md "scope: nothing"

reset
touch_file crates/alone/src/lib.rs
g commit -q -a -m change
run --plan
expect "a committed change counts" 0 "changed: alone "
reset
g rm -q -r crates/alone
run --plan
expect "a removed crate" 0 "scope: whole workspace, because of: crates/alone/"
reset
g rm -q Cargo.lock
g commit -q -m remove
run --plan
expect "a removed file counts" 0 "scope: whole workspace, because of: Cargo.lock"
reset
g rm -q -r crates/alone
g commit -q -m remove
run --plan
expect "a removed crate, committed" 0 "scope: whole workspace, because of: crates/alone/"

# Task 0274. A file that moves to another crate changes both crates. It has content: git finds the
# rename, and a list with renames holds only the new path.
reset
printf 'pub fn moved() -> u32 {\n    42\n}\n' >"$w/crates/alone/src/moved.rs"
g add -A
g commit -q -m "a file to move"
g mv crates/alone/src/moved.rs crates/base/src/moved.rs
run --plan --base HEAD
expect "git mv to another crate keeps the source crate" 0 "changed: alone (crates/alone/src/moved.rs), base (crates/base/src/moved.rs)"
g commit -q -m move
run --plan --base HEAD~1
expect "the same move, committed" 0 "changed: alone (crates/alone/src/moved.rs), base (crates/base/src/moved.rs)"

# A renamed crate that includes UI files: its new name is not in UI_USERS.
reset
for file in Cargo.toml crates/lw-web/Cargo.toml; do
  sed 's/^name = "lw-web"/name = "lw-webui"/; s/^lw-web = {/lw-webui = {/' "$w/$file" >"$tmp/toml"
  cp "$tmp/toml" "$w/$file"
done
g commit -q -a -m "rename a UI user"
touch_file src/web/ui/a.ts
run --plan --base HEAD
expect "a renamed UI user crate" 0 "scope: whole workspace, because of: src/web/ui/a.ts"

# UI_USERS against the code of this repository: a new or renamed user must change the list.
rc=0
out="UI users: $(cd "$here/.." && grep -rlE --include='*.rs' 'include_str!\("[./]*/src/web/ui/' crates | cut -d/ -f2 | sort -u | tr '\n' ' ')"
expect "UI_USERS names each crate that includes a UI file" 0 \
  "UI users: $(sed -n 's/^UI_USERS = (\(.*\))$/\1/p' "$here/verify-changed.sh" | tr -d '",') "

# The run itself. The stub of docker prints $tmp/container and ends with $tmp/status. Each stub
# of docker first answers the rustc question of the script (STUB_RUSTC, default the pin), lists
# its other calls in $tmp/docker.log, and has no image except $IMAGE.
mkdir "$tmp/bin"
export IMAGE=lw-verify-test
# shellcheck disable=SC2016 # $1, $* and $@ are text of the stub
rustc_stub=$(printf 'case "$*" in\n  *"rustc --version"*) echo "rustc ${STUB_RUSTC:-%s} (0123abc 2026-01-01)"; exit 0 ;;\n  "image inspect $IMAGE") exit 0 ;;\n  "image inspect "*) exit 1 ;;\nesac\necho "$*" >>"%s/docker.log"\n' "$pin" "$tmp")
# shellcheck disable=SC2016 # $1 and $@ are text of the stub
printf '#!/bin/sh\n[ "$1 $2 $3" = "heavy run --" ] || exit 3\nshift 3\nexec "$@"\n' >"$tmp/bin/ak" # a slot first
# shellcheck disable=SC2016 # $* and $(...) are text of the stub
printf '#!/bin/sh\n%s\necho "$*" >"%s/args"\ncat "%s/container"\nexit "$(cat "%s/status")"\n' "$rustc_stub" "$tmp" "$tmp" "$tmp" >"$tmp/bin/docker"
chmod +x "$tmp/bin/ak" "$tmp/bin/docker"
PATH=$tmp/bin:$PATH
phase_out() { printf '@@verify begin %s\n%b\n@@verify end %s %s\n' "$1" "$3" "$1" "$2"; } # name exit lines
container() { # status, clippy exit, clippy lines, test exit, test lines
  echo "$1" >"$tmp/status"
  {
    phase_out clippy "$2" "$3"
    for name in clippy-build clippy-no-default clippy-no-default-build; do phase_out "$name" 0 ""; done
    phase_out tests "$4" "$5"
  } >"$tmp/container"
}
passed='test result: ok. 3 passed; 0 failed'
lint='    Checking mid\nerror: length comparison to zero\n --> crates/mid/src/lib.rs:2:5'
broken='test t::boom ... FAILED\n\n---- t::boom stdout ----\nassertion failed at crates/base/src/lib.rs:9\n\n'"$passed"

reset
touch_file crates/alone/src/lib.rs
container 0 0 "" 0 "$passed\n$passed"
run
expect "green" 0 "clippy: ok" "tests passed: 6" "verify-changed: ok" "full log: "
expect "green: the selection reaches cargo" 0 "scope: 1 crates"
out=$(cat "$tmp/args")
expect "docker gets the crate" 0 "--in-container -p alone"
container 1 101 "$lint" 0 "$passed"
run
expect "a lint fails and is named" 1 "clippy: FAILED" "crates/mid/src/lib.rs:2:5" "tests: ok" "verify-changed: FAIL"
container 1 0 "" 101 "$broken"
run
expect "a test fails and is named" 1 "clippy: ok" "t::boom" "assertion failed at crates/base/src/lib.rs:9" "full log: "
# Task 0274: a failed phase is never exit 0, also when the container itself ends with 0.
container 0 101 "$lint" 0 "$passed"
run
expect "a failed lint in a container that ends with 0" 1 "clippy: FAILED" "verify-changed: FAIL"
container 0 0 "" 101 "$broken"
run
expect "a failed test in a container that ends with 0" 1 "tests: FAILED" "verify-changed: FAIL"
container 1 0 "" 0 "$passed"
run
expect "a container that fails after green phases" 1 "tests: ok" "verify-changed: FAIL"
echo 125 >"$tmp/status"
echo "docker: no such image" >"$tmp/container"
run
expect "the container does not start" 2 "did not finish" "no such image"

# Task 0484: the rustc of the image must be the pin, else one line and exit 3 before any build.
container 0 0 "" 0 "$passed"
rm -f "$tmp/args"
export STUB_RUSTC=1.0.0 # not `VAR=x run`: sh keeps an assignment before a function call
run
unset STUB_RUSTC
expect "an image of another rustc stops before the build" 3 "image rustc 1.0.0, need $pin"
[ ! -e "$tmp/args" ] || { echo "FAIL: an image of another rustc started the checks"; failed=1; }
case "$out" in
  *"running in Docker"* | *"verify-changed: "*) printf 'FAIL: the toolchain stop says more than the plan and one line:\n%s\n' "$out"; failed=1 ;;
esac
# Without IMAGE: the CI image of the repository (ci/Containerfile with the pin), built when missing.
: >"$tmp/docker.log"
run_default
expect "the default image is the CI image of the repository" 0 "verify-changed: ok"
out=$(cat "$tmp/docker.log")
expect "a missing CI image is built with the pin" 0 "build --build-arg RUST_CHANNEL=$pin -t linkwatch-ci:rust$pin-" "-f "
case "$out" in *deskd-dev-check*) echo "FAIL: the default image is still deskd-dev-check"; failed=1 ;; esac
reset
touch_file docs/a.md
rm "$tmp/args"
run
expect "only docs" 0 "nothing to compile or test"
[ ! -e "$tmp/args" ] || { echo "FAIL: only docs started docker"; failed=1; }

# M1: commits that are only local, on master itself, are checked.
start=$(g rev-parse master)
on_master() { # origin/master: "start" or "none"
  reset
  g switch -q master
  g update-ref -d refs/remotes/origin/master
  [ "$1" = none ] || g update-ref refs/remotes/origin/master "$start"
  touch_file crates/alone/src/lib.rs
  g commit -q -a -m local
}
off_master() {
  g reset -q --hard "$start"
  g update-ref -d refs/remotes/origin/master
  g switch -q work
}
on_master start
run --plan
expect "a commit on master that origin/master lacks" 0 "changed: alone "
off_master
on_master none
run --plan
expect "a commit on master without origin/master" 0 "scope: whole workspace"
off_master
reset
touch_file crates/alone/src/lib.rs
g commit -q -a -m pushed
g update-ref refs/remotes/origin/master HEAD
run --plan
expect "an older base wins over origin/master at HEAD" 0 "changed: alone "
off_master

# Task 0274: no commit over master, and a detached HEAD.
reset
g update-ref refs/remotes/origin/master "$start"
run --plan
expect "a branch with no commit over master" 0 "changed files: 0" "scope: nothing"
g switch -q --detach
touch_file crates/alone/src/lib.rs
g commit -q -a -m detached
run --plan
expect "a detached HEAD with origin/master" 0 "changed: alone "
g update-ref -d refs/remotes/origin/master
run --plan
expect "a detached HEAD without origin/master" 0 "scope: whole workspace"
g switch -q work

# Task 0274: a shallow clone. The new origin/master and the local commits have no common commit.
on_master none
s=$tmp/shallow
git clone -q --depth 1 "file://$w" "$s"
echo "// local" >>"$s/crates/alone/src/lib.rs"
git -C "$s" -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null -c commit.gpgsign=false commit -q -a -m local
g commit -q --allow-empty -m newer
git -C "$s" fetch -q --depth 1 origin master
if git -C "$s" merge-base origin/master HEAD >/dev/null; then echo "FAIL: the shallow clone has a merge-base"; failed=1; fi
rc=0
out=$(sh "$s/scripts/verify-changed.sh" --plan 2>&1) || rc=$?
expect "a shallow clone, local commits on master" 0 "scope: whole workspace"
git -C "$s" switch -q -c topic
rc=0
out=$(sh "$s/scripts/verify-changed.sh" --plan 2>&1) || rc=$?
expect "a shallow clone, a branch at master" 0 "scope: whole workspace"
off_master

# The container path, with a stub cargo. STUB_BREAKS names the compilation that is broken.
real_cargo=$(command -v cargo)
cat >"$tmp/bin/cargo" <<STUB
#!/bin/sh
[ "\$1" != metadata ] || exec "$real_cargo" "\$@"
echo "\$*" >>"$tmp/cargo.log"
case "\${STUB_BREAKS:-}: \$*" in
  "all: "*) ;;
  "no-default: clippy "*--no-default-features*) ;;
  "build: clippy "*--all-targets*) exit 0 ;;
  "build: clippy "*) ;;
  *) exit 0 ;;
esac
echo "error: stub breaks this compilation"
exit 101
STUB
cat >"$tmp/bin/docker" <<STUB
#!/bin/sh
$rustc_stub
while [ "\$1" != --in-container ]; do shift; done
VERIFY_CHANGED_REPO="$w" VERIFY_CHANGED_WORK="$tmp/work" exec sh "$w/scripts/verify-changed.sh" "\$@"
STUB
chmod +x "$tmp/bin/cargo" "$tmp/bin/docker"

reset
touch_file crates/alone/src/lib.rs
: >"$tmp/cargo.log"
run
expect "container path, green" 0 "verify-changed: ok"
flags="clippy --locked --keep-going"
out=$(cat "$tmp/cargo.log") rc=0
expect "the cargo command lines" 0 "$flags --all-targets -p alone -- -D warnings" "$flags -p alone -- -D warnings" \
  "$flags --all-targets --no-default-features -p alone -- -D warnings" \
  "$flags --no-default-features -p alone -- -D warnings" "test --locked --no-fail-fast -p alone"
export STUB_BREAKS=no-default # M2
run
expect "code that only a build without features compiles" 1 "clippy: ok" "clippy-no-default: FAILED" "tests: ok"
export STUB_BREAKS=build # M3
run
expect "code that needs a dev-dependency feature" 1 "clippy: ok" "clippy-build: FAILED" "tests: ok"
rc=0 # the exit code of the container path itself; the summary on the host reads the phases
out=$(VERIFY_CHANGED_REPO="$w" VERIFY_CHANGED_WORK="$tmp/work" CARGO_TARGET_DIR="$tmp/direct" \
  sh "$w/scripts/verify-changed.sh" --in-container -p alone 2>&1) || rc=$?
expect "the container path ends with 1 after a failed phase" 1 "@@verify end clippy-build 101" "@@verify end tests 0"
unset STUB_BREAKS
# Task 0274: the tar that reads the tree fails after it wrote a whole archive.
real_tar=$(command -v tar)
cat >"$tmp/bin/tar" <<STUB
#!/bin/sh
"$real_tar" "\$@" || exit
case " \$* " in *" -cf "*) exit 2 ;; esac
STUB
chmod +x "$tmp/bin/tar"
: >"$tmp/cargo.log"
run
expect "a failed tar on the source side" 2 "did not finish" "the copy of the source tree failed"
[ ! -s "$tmp/cargo.log" ] || { echo "FAIL: cargo ran on a copy that failed"; failed=1; }
rm "$tmp/bin/tar"
run
expect "the next run after a failed copy" 0 "verify-changed: ok"
export STUB_BREAKS=all # M1, the whole run
on_master start
run
expect "a broken local commit on master" 1 "changed: alone " "verify-changed: FAIL"
off_master
unset STUB_BREAKS

# A real `cargo test`, a build folder that stays, and the mounts and variables that docker gets.
cat >"$tmp/bin/cargo" <<STUB
#!/bin/sh
case "\$1" in metadata | test) exec "$real_cargo" "\$@" ;; esac
STUB
cat >"$tmp/bin/docker" <<STUB
#!/bin/sh
$rustc_stub
while [ "\$1" != --in-container ]; do
  case "\$1" in
    *:/repo:ro) export VERIFY_CHANGED_REPO="\${1%:/repo:ro}" ;;
    CARGO_TARGET_DIR=/target) export CARGO_TARGET_DIR="$tmp/target" ;;
    VERIFY_CHANGED_*=*) export "\$1" ;;
  esac
  shift
done
VERIFY_CHANGED_WORK="$tmp/work" exec sh "\$VERIFY_CHANGED_REPO/scripts/verify-changed.sh" "\$@"
STUB
chmod +x "$tmp/bin/docker"
if ! command -v flock >/dev/null 2>&1; then # macOS: no locks here, but the removal still runs
  # shellcheck disable=SC2016 # $1 and $@ are text of the stub
  printf '#!/bin/sh\n[ "$1" != -n ] || { shift 3; exec "$@"; }\n' >"$tmp/bin/flock"
  chmod +x "$tmp/bin/flock"
fi

# Task 0366: a source with a file time older than the last build is still built again.
reset
printf '#[test]\nfn first() {}\n' >"$w/crates/alone/src/lib.rs"
(cd "$w" && "$real_cargo" generate-lockfile --offline -q)
g commit -q -a -m real
printf '// changed\n' >>"$w/crates/alone/src/lib.rs"
run --base HEAD
expect "real cargo: the first build" 0 "tests passed: 1" "verify-changed: ok"
printf '#[test]\nfn older_than_the_build() {\n    panic!()\n}\n' >>"$w/crates/alone/src/lib.rs"
touch -t 202001010000 "$w/crates/alone/src/lib.rs"
run --base HEAD
expect "a changed source with an old file time is built again" 1 "older_than_the_build"

# The same worktree after a branch without task 0366: that script copies the host file times and
# builds into the folder that the hash of the path alone names. Its binary must not be used here.
printf '#[test]\nfn back_again() {\n    panic!()\n}\n' >>"$w/crates/alone/src/lib.rs"
run --base HEAD
expect "a failing test before the branch switch" 1 "back_again"
rm -rf "$tmp/work" && cp -Rp "$w" "$tmp/work" && rm -rf "$tmp/work/.git"
printf '#[test]\nfn other_branch() {}\n' >"$tmp/work/crates/alone/src/lib.rs"
old_key=$(printf '%s' "$(cd "$w" && pwd -P)" | git hash-object --stdin | cut -c1-16)
(cd "$tmp/work" && CARGO_TARGET_DIR="$tmp/target/wt/$old_key" RUSTFLAGS="-D warnings" "$real_cargo" test -q -p alone >/dev/null 2>&1)
run --base HEAD
expect "back from that branch, the own test runs again" 1 "back_again"

# VERIFY_CHANGED_TREE (tasks 0360, 0366): one build folder for each worktree; a run removes the
# folders of the worktrees that are gone. The second worktree has a space in its path.
folders() { # name of the check, number of folders in wt/
  rc=0 where="all builds in wt/"
  [ ! -e "$tmp/target/debug" ] || where="a build outside wt/"
  out="folders: $(find "$tmp/target/wt" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' '), $where"
  expect "$1" 0 "folders: $2, all builds in wt/"
}
rm -rf "$tmp/target"
b="$tmp/tree b"
g worktree add -q --detach "$b" HEAD
printf '#[test]\nfn only_in_b() {\n    panic!()\n}\n' >>"$b/crates/alone/src/lib.rs"
touch -t 202001010000 "$b/crates/alone/src/lib.rs"
git -C "$w" checkout -q -- crates/alone/src/lib.rs
printf '// worktree a\n' >>"$w/crates/alone/src/lib.rs"
mkdir -p "$tmp/target/wt/removed-worktree"
run --base HEAD
expect "worktree a, green" 0 "tests passed: 1"
folders "a has one folder, the folder of a removed worktree is gone" 1
rc=0
out=$(sh "$b/scripts/verify-changed.sh" --base HEAD 2>&1) || rc=$?
expect "worktree b after a runs its own test" 1 "only_in_b"
folders "each worktree has its own folder" 2
run --base HEAD
expect "worktree a after b, green" 0 "tests passed: 1"
folders "the folder of a live worktree stays" 2
g worktree remove --force "$b"
run --base HEAD
folders "the folder of b goes after its worktree" 1

[ "$failed" = 0 ] && echo "verify-changed tests: all passed"
exit "$failed"

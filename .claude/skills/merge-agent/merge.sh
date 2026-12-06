#!/bin/sh
# Merge one agent branch into master the way docs/process/coordinator.md says, in order:
#   1. checks: main checkout, on master, clean tree, branch exists and changes at least one file
#   2. before the merge: file ownership (--owns <brief file>), removed tests, a raised ratchet
#      baseline and changed lint or compiler config (also [lints] in a Cargo.toml) stop it
#      (--allow-test-removal, --allow-baseline-raise, --allow-config-change: owner only, off by default)
#   3. git merge --no-ff (CHANGELOG.md merges with merge=union, .gitattributes)
#   4. copies the agent's gitignored testdata/golden/local-*/*.json into the main checkout (rule 11)
#   5. full CI: Docker on lw-target-master, or the device CI with CI_HOST (run_ci); skipped
#      with --no-ci. Red CI undoes the merge: master goes back to the saved HEAD, new untracked
#      files go, and the copied local golden files get their old content back
#   6. git push origin master
#   7. removes the agent worktree (unlocked first) and deletes the merged branch
# Usage: sh .claude/skills/merge-agent/merge.sh <branch> [--owns <brief file>] [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] [--allow-baseline-raise] [--allow-config-change] [-m <message>]
#        sh .claude/skills/merge-agent/merge.sh --finish [--no-push]
# --owns: a file with the brief; the paths or globs in backticks on its "Files you own:" line and
# the indented lines below it are the files the branch may change (CHANGELOG.md and tasks/*.md
# always may). Without --owns the script prints the file list for a check by hand.
# Series (one CI for several branches): merge each with --no-ci (steps 1-4 only: no CI, no push,
# the worktree stays), then --finish: one full CI on master; green -> push and remove the worktrees
# of the merged branches; red -> nothing is pushed or undone, and it prints the merges to bisect.
# Stops at the first failure and prints what is left to do. Never force-pushes.
set -eu
die() { printf 'merge-agent: %s\n' "$1" >&2; exit 1; }

# Full CI. The log goes to a file, so the coordinator's context gets only the result. Returns the
# CI exit status; prints the log path either way. Default: Docker CI on lw-target-master. With
# CI_HOST set (task 0248): the host checks (trailers, task files), then the device CI of agent-kit
# runs HEAD on that host (CI_HOST=auto: a free one); AK_CI_REMOTE is the path of its
# scripts/ci-remote.sh. A remote failure of any kind is red; there is no fallback to a local run.
run_ci() {
  echo "== CI on the merged master"
  ci_log=$(mktemp "${TMPDIR:-/tmp}/merge-agent-ci.XXXXXX")
  ci_rc=0
  top=$(git rev-parse --show-toplevel)
  if [ -n "${CI_HOST:-}" ]; then
    [ -f "${AK_CI_REMOTE:-}" ] || die "CI_HOST is set, but AK_CI_REMOTE does not name agent-kit's scripts/ci-remote.sh"
    echo "== CI runs on $CI_HOST"
    { sh "$top/scripts/ci.sh" --host-checks && sh "$AK_CI_REMOTE" --repo "$top"; } >"$ci_log" 2>&1 || ci_rc=$?
  else
    TARGET_VOLUME=lw-target-master sh "$top/scripts/ci.sh" --docker >"$ci_log" 2>&1 || ci_rc=$?
  fi
  if [ "$ci_rc" -ne 0 ]; then
    echo "merge-agent: CI failed. Not pushed. Full log: $ci_log. Last lines:" >&2
    tail -n 25 "$ci_log" >&2
    return 1
  fi
  echo "CI green (full log: $ci_log): $(tail -n 1 "$ci_log")"
}

main_checkout_on_clean_master() {
  [ "$(git rev-parse --git-dir)" = "$(git rev-parse --git-common-dir)" ] || die "run this in the main checkout, not in a worktree"
  [ "$(git branch --show-current)" = master ] || die "the main checkout is not on master"
  [ -z "$(git status --porcelain --untracked-files=no)" ] || die "the tree has uncommitted changes"
}

# remove_worktree DIR BRANCH: Claude Code locks agent worktrees, so unlock first.
remove_worktree() {
  git worktree unlock "$1" 2>/dev/null || true
  git worktree remove "$1" && echo "removed worktree $1" && git branch -d -q "$2" && echo "deleted branch $2"
}

# owned_globs FILE: the backticked items of the "Files you own:" line and its indented lines.
owned_globs() {
  awk '
    /Files you own:|You may edit:/ { on=1; print; next }
    on && /^[ \t]+[^ \t]/ { print; next }
    on { exit }' "$1" | grep -o '`[^`]*`' | tr -d '`' || true
}

# check_ownership FILE: stops when the branch changes a file that no owned glob matches.
check_ownership() {
  [ -f "$1" ] || die "brief file not found: $1"
  globs=$(owned_globs "$1")
  [ -n "$globs" ] || die "no paths in backticks after 'Files you own:' in $1"
  outside=
  set -f  # the globs are patterns, not paths on disk
  for f in $(git diff --name-only "master...$branch"); do
    ok=no
    for g in $globs CHANGELOG.md 'tasks/*.md'; do
      # shellcheck disable=SC2254  # $g is a pattern on purpose
      case "$f" in $g|$g/*) ok=yes; break ;; esac
    done
    [ "$ok" = yes ] || outside="$outside $f"
  done
  set +f
  [ -z "$outside" ] || die "files outside 'Files you own' ($1):$outside. Send the branch back; nothing merged."
  echo "== ownership: every changed file is in the brief"
}

# check_removed_tests: stops before the merge when the branch removes #[test] lines or test files.
check_removed_tests() {
  removed=$(git diff "master...$branch" -- '*.rs' | grep -cE '^-[[:space:]]*#\[(test|tokio::test)' || true)
  added=$(git diff "master...$branch" -- '*.rs' | grep -cE '^\+[[:space:]]*#\[(test|tokio::test)' || true)
  gone=$(git diff --name-only --diff-filter=D "master...$branch" |
    grep -E '(^|/)tests?/|_tests?\.rs$|\.test\.[jt]s$|(^|/)test_[^/]*\.py$' || true)
  [ "$allow_test_removal" = no ] || return 0
  if [ "$removed" -gt "$added" ] || [ -n "$gone" ]; then
    echo "merge-agent: $branch removes $removed test attributes and adds $added; deleted test files: ${gone:-none}." >&2
    die "nothing merged. Rerun with --allow-test-removal only if the owner agrees"
  fi
}

# Ratchet baselines: their numbers may only shrink (ADR 0006). Names like ratchet-baseline.toml,
# tools/size-baseline.json, tools/agent-context-budget.json.
baseline_files='(^|/)[^/]*baseline[^/]*\.(json|toml)$|(^|/)[^/]*budget[^/]*\.json$'

# baseline_numbers: stdin is a JSON or TOML baseline. Prints "<section>|<key><TAB><number>" for
# each JSON "key": N, TOML key = N and TOML key = { count = N, ... }. Strings and dates are skipped.
baseline_numbers() {
  awk '
    /^[ \t]*#/ { next }
    /^[ \t]*\[/ { sec = $0; gsub(/[ \t]/, "", sec); next }
    /"[^"]*"[ \t]*:[ \t]*\{[ \t]*$/ { sec = $0; sub(/^[ \t]*"/, "", sec); sub(/".*/, "", sec); next }
    {
      s = $0; found = 0
      while (match(s, /"[^"]*"[ \t]*:[ \t]*-?[0-9]+/)) {
        m = substr(s, RSTART, RLENGTH); s = substr(s, RSTART + RLENGTH)
        k = m; sub(/^"/, "", k); sub(/"[ \t]*:.*/, "", k)
        v = m; sub(/.*:[ \t]*/, "", v)
        print sec "|" k "\t" v; found = 1
      }
      if (found || $0 !~ /=/) next
      k = $0; sub(/[ \t]*=.*/, "", k); gsub(/^[ \t]+|"/, "", k)
      rest = $0; sub(/^[^=]*=[ \t]*/, "", rest)
      if (rest ~ /^-?[0-9]+[ \t]*(#.*)?$/) { v = rest; sub(/[ \t#].*/, "", v); print sec "|" k "\t" v }
      else if (match(rest, /count[ \t]*=[ \t]*-?[0-9]+/)) {
        v = substr(rest, RSTART, RLENGTH); sub(/.*=[ \t]*/, "", v); print sec "|" k "\t" v
      }
    }'
}

# check_baselines: stops before the merge when the branch raises a ratchet baseline: a number in
# a baseline file grows, or a new key appears. Lower numbers, removed keys and reason texts pass.
check_baselines() {
  [ "$allow_baseline_raise" = no ] || return 0
  mb=$(git merge-base master "$branch")
  raised=
  for f in $(git diff --name-only "master...$branch" | grep -E "$baseline_files" || true); do
    { git show "$mb:$f" 2>/dev/null || true; } | baseline_numbers >"$work/baseline.old"
    { git show "$branch:$f" 2>/dev/null || true; } | baseline_numbers >"$work/baseline.new"
    up=$(awk -F '\t' 'FILENAME == ARGV[1] { old[$1] = $2; next }
      !($1 in old) { print $1 " (new: " $2 ")"; next }
      $2 + 0 > old[$1] + 0 { print $1 " (" old[$1] " -> " $2 ")" }' "$work/baseline.old" "$work/baseline.new")
    [ -z "$up" ] || raised="$raised$(printf '\n  %s: ' "$f")$(echo "$up" | paste -sd ' ' -)"
  done
  [ -n "$raised" ] || return 0
  echo "merge-agent: $branch raises a ratchet baseline (a baseline may only shrink):$raised" >&2
  die "nothing merged. Send the branch back. Rerun with --allow-baseline-raise only if the owner agrees"
}

# Linter and compiler config: clippy, rustfmt, toolchain, cargo config, cargo-deny, typos, the
# agent-kit ratchet rules, tsconfig, eslint, ruff, shellcheck. In Cargo.toml only the lints tables.
config_files='(^|/)\.?clippy\.toml$|(^|/)\.?rustfmt\.toml$|(^|/)rust-toolchain(\.toml)?$|(^|/)\.cargo/config(\.toml)?$|(^|/)deny\.toml$|(^|/)_?typos\.toml$|(^|/)\.agent-kit\.toml$|(^|/)tsconfig[^/]*\.json$|(^|/)\.?eslint[^/]*$|(^|/)\.?ruff\.toml$|(^|/)\.shellcheckrc$'

# lints_tables: stdin is a Cargo.toml. Prints the lines of [lints], [lints.*], [workspace.lints]
# and [workspace.lints.*], and dotted or inline `lints` keys; no comments, no blank lines.
lints_tables() {
  awk '/^[ \t]*\[/ { on = ($0 ~ /^[ \t]*\[(workspace\.)?lints[].]/) }
    /^[ \t]*(#|$)/ { next }
    on || /^[ \t]*(workspace\.)?lints[ \t]*[.=]/'
}

# check_config: stops before the merge when the branch changes a linter or compiler config file,
# or the lints tables of a Cargo.toml. A dependency bump passes; a deleted Cargo.toml (the whole
# crate goes) passes.
check_config() {
  [ "$allow_config_change" = no ] || return 0
  mb=$(git merge-base master "$branch")
  changed=$(git diff --name-only "master...$branch" | grep -E "$config_files" || true)
  for f in $(git diff --name-only "master...$branch" | grep -E '(^|/)Cargo\.toml$' || true); do
    git cat-file -e "$branch:$f" 2>/dev/null || continue
    { git show "$mb:$f" 2>/dev/null || true; } | lints_tables >"$work/lints.old"
    git show "$branch:$f" | lints_tables >"$work/lints.new"
    cmp -s "$work/lints.old" "$work/lints.new" || changed="$changed $f([lints])"
  done
  [ -n "$changed" ] || return 0
  echo "merge-agent: $branch changes linter or compiler config:$changed" >&2
  die "nothing merged. Send the branch back. Rerun with --allow-config-change only if the owner agrees"
}

# undo_merge: back to $before after red CI. Local golden files get their old content back; files
# that CI made (ts-rs bindings) and that were not there before go. Older untracked files stay.
undo_merge() {
  git reset -q --hard "$before"
  git ls-files --others --exclude-standard | sort >"$work/untracked.after"
  comm -13 "$work/untracked.before" "$work/untracked.after" | while IFS= read -r f; do
    rm -f -- "$f" && echo "removed new untracked file: $f"
  done
  while IFS="$(printf '\t')" read -r dst bak; do
    if [ "$bak" = - ]; then rm -f -- "$dst"; else cp "$bak" "$dst"; fi
    echo "restored local golden: $dst"
  done <"$work/golden.copied"
  echo "merge-agent: merge undone; master is back at $(git rev-parse --short HEAD)" >&2
}

if [ "${1:-}" = "--finish" ]; then
  shift; push=yes
  [ "${1:-}" = "--no-push" ] && push=no
  main_checkout_on_clean_master
  base=origin/master
  git rev-parse --verify -q "$base" >/dev/null || base=$(git rev-list --max-parents=0 HEAD | tail -n 1)
  echo "== series since $base:"
  git log --first-parent --merges --oneline "$base..HEAD"
  if ! run_ci; then
    echo "merge-agent: find the branch that broke it (one step per merge):" >&2
    echo "  git bisect start --first-parent HEAD $base && git bisect run sh scripts/ci.sh --docker" >&2
    echo "  then: git revert -m 1 <bad merge>, send that task back, rerun --finish" >&2
    exit 1
  fi
  if [ "$push" = yes ]; then git push origin master; else echo "== CI green; not pushed (--no-push)"; fi
  # Remove clean agent worktrees whose branch is now in master.
  git worktree list --porcelain | awk '/^worktree /{p=substr($0,10)} /^branch refs\/heads\//{print p "\t" substr($0,19)}' |
  while IFS="$(printf '\t')" read -r wt b; do
    case "$wt" in */.t3/worktrees/*|*/.claude/worktrees/*) ;; *) continue ;; esac
    git merge-base --is-ancestor "$b" HEAD || continue
    [ -z "$(git -C "$wt" status --porcelain)" ] || { echo "kept $wt (local changes)"; continue; }
    remove_worktree "$wt" "$b" || echo "kept $wt (git worktree remove failed)"
  done
  echo "== series done"
  exit 0
fi
[ $# -ge 1 ] || die "usage: merge.sh <branch> [--owns <brief file>] [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] [--allow-baseline-raise] [--allow-config-change] [-m <message>] | merge.sh --finish [--no-push]"
branch=$1; shift
push=yes keep=no msg='' allow_test_removal=no allow_baseline_raise=no allow_config_change=no ci=yes owns=''
while [ $# -gt 0 ]; do
  case "$1" in
    --owns) [ $# -ge 2 ] || die "--owns needs a brief file"; owns=$2; shift ;;
    --no-push) push=no ;;
    --no-ci) ci=no; push=no; keep=yes ;;
    --keep-worktree) keep=yes ;;
    --allow-test-removal) allow_test_removal=yes ;;
    --allow-baseline-raise) allow_baseline_raise=yes ;;
    --allow-config-change) allow_config_change=yes ;;
    -m) [ $# -ge 2 ] || die "-m needs a message"; msg=$2; shift ;;
    *) die "unknown option: $1" ;;
  esac
  shift
done

# 1. Checks.
root=$(git rev-parse --show-toplevel)
main_checkout_on_clean_master
git rev-parse --verify -q "refs/heads/$branch" >/dev/null || die "no local branch $branch"
ahead=$(git rev-list --count "master..$branch")
[ "$ahead" -gt 0 ] || die "$branch has no commits that master does not have"
[ -n "$(git diff --name-only "master...$branch")" ] ||
  die "$branch changes no file (empty commits, or commits that cancel out); nothing merged. Send it back"
wt=$(git worktree list --porcelain | awk -v b="refs/heads/$branch" '/^worktree /{p=substr($0,10)} $0=="branch " b {print p}')
if [ -n "$wt" ] && [ -n "$(git -C "$wt" status --porcelain --untracked-files=no)" ]; then
  die "the agent worktree $wt has uncommitted changes; ask the agent to commit them first"
fi
echo "== $branch ($ahead commits):"
git log --oneline "master..$branch"
echo "== files the merge changes (compare with the brief):"
git diff --name-status "master...$branch" | head -n 60

# 2. Before the merge: ownership, removed tests, raised baselines, lint and compiler config.
work=$(mktemp -d "${TMPDIR:-/tmp}/merge-agent.XXXXXX")
trap 'rm -rf "$work"' EXIT
if [ -n "$owns" ]; then check_ownership "$owns"; else echo "== ownership not checked (no --owns): compare the list above with the brief"; fi
check_removed_tests
check_baselines
check_config

before=$(git rev-parse HEAD)
git ls-files --others --exclude-standard | sort >"$work/untracked.before"
: >"$work/golden.copied"

# 3. Merge.
echo "== merging $branch into master (master was $(git rev-parse --short "$before"))"
[ -n "$msg" ] || msg="Merge branch '$branch' ($(git log -1 --format=%s "$branch"))"
if ! git merge --no-ff -m "$msg" "$branch"; then
  echo "merge-agent: merge conflict. Resolve it, commit, then run CI by hand (SKILL.md). Undo: git merge --abort" >&2
  git diff --name-only --diff-filter=U >&2
  exit 1
fi
if grep -nE '^(<<<<<<<|>>>>>>>|=======$)' CHANGELOG.md >/dev/null 2>&1; then
  die "CHANGELOG.md has conflict markers; fix them and amend the merge"
fi
dup=$(awk '/^## /{sec=$0} /^### /{k=sec"|"$0; if (seen[k]++) print NR": "$0}' CHANGELOG.md)
[ -z "$dup" ] || printf 'merge-agent: warning: repeated CHANGELOG heading (union merge); join the sections:\n%s\n' "$dup" >&2

# 4. Local golden outputs (gitignored, so the merge does not bring them). The old content is
# kept in $work, so a red CI can put it back.
if [ -n "$wt" ]; then
  for d in "$wt"/testdata/golden/local-*/; do
    [ -d "$d" ] || continue
    name=$(basename "$d")
    [ -d "$root/testdata/golden/$name" ] || continue
    for f in "$d"*.json; do
      [ -f "$f" ] || continue
      dst="$root/testdata/golden/$name/$(basename "$f")"
      cmp -s "$f" "$dst" && continue
      bak=-
      if [ -f "$dst" ]; then bak="$work/$name.$(basename "$f")"; cp "$dst" "$bak"; fi
      cp "$f" "$dst" && printf '%s\t%s\n' "$dst" "$bak" >>"$work/golden.copied" && echo "copied local golden: $name/$(basename "$f")"
    done
  done
fi

# 5. CI (skipped with --no-ci: the series runs it once with --finish).
if [ "$ci" = no ]; then
  echo "== merged without CI (--no-ci). Merge the next branch the same way, then: sh .claude/skills/merge-agent/merge.sh --finish"
  exit 0
fi
if ! run_ci; then
  undo_merge
  echo "merge-agent: send the branch back with the failing gate, or fix it on master and merge again" >&2
  exit 1
fi

# 6. Push.
if [ "$push" = no ]; then echo "== merged and CI green; not pushed (--no-push)"; exit 0; fi
git push origin master

# 7. Clean up.
if [ "$keep" = no ] && [ -n "$wt" ]; then
  remove_worktree "$wt" "$branch" || echo "merge-agent: worktree $wt not removed (untracked files?); remove it by hand" >&2
fi
echo "== done: $branch merged, CI green, pushed"

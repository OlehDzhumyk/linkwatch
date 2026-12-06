#!/bin/sh
# Merge one agent branch into master the way docs/process/coordinator.md says, in order:
#   1. checks: main checkout, on master, clean tree, branch exists and changes at least one file
#   2. before the merge (gates.py, python3 3.11+): file ownership (--owns <brief file>), removed
#      tests, a raised ratchet baseline and changed lint or compiler config (also [lints] in a
#      Cargo.toml) stop it. A rename counts as a delete and an add. A file the gate cannot parse
#      stops it. --allow-test-removal, --allow-baseline-raise, --allow-config-change: owner only.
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
# of the merged branches only; red -> nothing is pushed or undone, and it prints the merges to bisect.
# Stops at the first failure and prints what is left to do. Never force-pushes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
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
  # Tips of the branches this series merged (second parent of each merge); read before the push.
  merged_tips=$(git log --first-parent --merges --format=%P "$base..HEAD" | awk '{for (i=2; i<=NF; i++) print $i}')
  if ! run_ci; then
    echo "merge-agent: find the branch that broke it (one step per merge):" >&2
    echo "  git bisect start --first-parent HEAD $base && git bisect run sh scripts/ci.sh --docker" >&2
    echo "  then: git revert -m 1 <bad merge>, send that task back, rerun --finish" >&2
    exit 1
  fi
  if [ "$push" = yes ]; then git push origin master; else echo "== CI green; not pushed (--no-push)"; fi
  # Remove clean agent worktrees of the branches this series merged. A branch that only sits in
  # master's history (a new reviewer worktree) stays: its tip is not a merge's second parent.
  if [ -n "$merged_tips" ]; then
    git worktree list --porcelain | awk '/^worktree /{p=substr($0,10)} /^branch refs\/heads\//{print p "\t" substr($0,19)}' |
    while IFS="$(printf '\t')" read -r wt b; do
      case "$wt" in */.t3/worktrees/*|*/.claude/worktrees/*) ;; *) continue ;; esac
      tip=$(git rev-parse --verify -q "refs/heads/$b") || continue
      printf '%s\n' "$merged_tips" | grep -Fqx "$tip" || continue
      [ -z "$(git -C "$wt" status --porcelain)" ] || { echo "kept $wt (local changes)"; continue; }
      remove_worktree "$wt" "$b" || echo "kept $wt (git worktree remove failed)"
    done
  fi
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
ahead=$(git rev-list --count "master..$branch" --)
[ "$ahead" -gt 0 ] || die "$branch has no commits that master does not have"
! git diff --quiet --no-ext-diff --no-textconv "master...$branch" -- ||
  die "$branch changes no file (empty commits, or commits that cancel out); nothing merged. Send it back"
wt=$(git worktree list --porcelain | awk -v b="refs/heads/$branch" '/^worktree /{p=substr($0,10)} $0=="branch " b {print p}')
if [ -n "$wt" ] && [ -n "$(git -C "$wt" status --porcelain --untracked-files=no)" ]; then
  die "the agent worktree $wt has uncommitted changes; ask the agent to commit them first"
fi
echo "== $branch ($ahead commits):"
git log --oneline "master..$branch" --
echo "== files the merge changes (compare with the brief):"
git -c core.quotePath=false diff --no-color --no-ext-diff --no-renames --name-status "master...$branch" -- | head -n 60

# 2. Before the merge: ownership, removed tests, raised baselines, lint and compiler config
# (gates.py; renames count as a delete and an add, so each gate sees the old path too).
command -v python3 >/dev/null || die "python3 (3.11 or later) is needed for the gates"
set -- "$branch"
[ -z "$owns" ] || set -- "$@" --owns "$owns"
[ "$allow_test_removal" = no ] || set -- "$@" --allow-test-removal
[ "$allow_baseline_raise" = no ] || set -- "$@" --allow-baseline-raise
[ "$allow_config_change" = no ] || set -- "$@" --allow-config-change
python3 -I "$here/gates.py" "$@" || die "nothing merged. Send the branch back, or rerun with the flag above only if the owner agrees"

work=$(mktemp -d "${TMPDIR:-/tmp}/merge-agent.XXXXXX")
trap 'rm -rf "$work"' EXIT
before=$(git rev-parse HEAD)
git ls-files --others --exclude-standard | sort >"$work/untracked.before"
: >"$work/golden.copied"

# 3. Merge.
echo "== merging $branch into master (master was $(git rev-parse --short "$before"))"
[ -n "$msg" ] || msg="Merge branch '$branch' ($(git log -1 --format=%s "$branch" --))"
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

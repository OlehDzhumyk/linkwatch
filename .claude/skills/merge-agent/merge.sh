#!/bin/sh
# Merge one agent branch into master the way docs/process/coordinator.md says, in order:
#   1. checks: main checkout, on master, clean tree, branch exists
#   2. git merge --no-ff (CHANGELOG.md merges with merge=union, .gitattributes)
#   3. copies the agent's gitignored testdata/golden/local-*/*.json into the main checkout (rule 11)
#   3b. prints the changed files; stops if the merge removes tests
#   4. full Docker CI on lw-target-master (full log to a file; prints only the result); skipped with --no-ci
#   5. git push origin master
#   6. removes the agent worktree and deletes the merged branch
# Usage: sh .claude/skills/merge-agent/merge.sh <branch> [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] [-m <message>]
#        sh .claude/skills/merge-agent/merge.sh --finish [--no-push]
# Series (one CI for several branches): merge each with --no-ci (steps 1-3b only: no CI, no push,
# the worktree stays), then --finish: one full CI on master; green -> push and remove the worktrees
# of the merged branches; red -> nothing is pushed, and it prints the merges to bisect.
# Stops at the first failure and prints what is left to do. Never force-pushes.
set -eu
die() { printf 'merge-agent: %s\n' "$1" >&2; exit 1; }

# Full Docker CI on lw-target-master. The log goes to a file, so the coordinator's context gets
# only the result. Returns the CI exit status; prints the log path either way.
run_ci() {
  echo "== CI on the merged master"
  ci_log=$(mktemp "${TMPDIR:-/tmp}/merge-agent-ci.XXXXXX")
  ci_rc=0
  TARGET_VOLUME=lw-target-master sh "$(git rev-parse --show-toplevel)/scripts/ci.sh" --docker >"$ci_log" 2>&1 || ci_rc=$?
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
    git worktree remove "$wt" && git branch -d -q "$b" && echo "removed worktree $wt and branch $b"
  done
  echo "== series done"
  exit 0
fi
[ $# -ge 1 ] || die "usage: merge.sh <branch> [--no-ci] [--no-push] [--keep-worktree] [--allow-test-removal] [-m <message>] | merge.sh --finish [--no-push]"
branch=$1; shift
push=yes keep=no msg= allow_test_removal=no ci=yes
while [ $# -gt 0 ]; do
  case "$1" in
    --no-push) push=no ;;
    --no-ci) ci=no; push=no; keep=yes ;;
    --keep-worktree) keep=yes ;;
    --allow-test-removal) allow_test_removal=yes ;;
    -m) [ $# -ge 2 ] || die "-m needs a message"; msg=$2; shift ;;
    *) die "unknown option: $1" ;;
  esac
  shift
done

# 1. Checks.
root=$(git rev-parse --show-toplevel)
[ "$(git rev-parse --git-dir)" = "$(git rev-parse --git-common-dir)" ] || die "run this in the main checkout, not in a worktree"
[ "$(git branch --show-current)" = master ] || die "the main checkout is not on master"
[ -z "$(git status --porcelain --untracked-files=no)" ] || die "the tree has uncommitted changes"
git rev-parse --verify -q "refs/heads/$branch" >/dev/null || die "no local branch $branch"
ahead=$(git rev-list --count "master..$branch")
[ "$ahead" -gt 0 ] || die "$branch has no commits that master does not have"
wt=$(git worktree list --porcelain | awk -v b="refs/heads/$branch" '/^worktree /{p=substr($0,10)} $0=="branch " b {print p}')
if [ -n "$wt" ] && [ -n "$(git -C "$wt" status --porcelain --untracked-files=no)" ]; then
  die "the agent worktree $wt has uncommitted changes; ask the agent to commit them first"
fi
echo "== merging $branch ($ahead commits) into master"
git log --oneline "master..$branch"

# 2. Merge.
[ -n "$msg" ] || msg="Merge branch '$branch' ($(git log -1 --format=%s "$branch"))"
if ! git merge --no-ff -m "$msg" "$branch"; then
  echo "merge-agent: merge conflict. Resolve it, commit, then rerun the steps from 3:" >&2
  git diff --name-only --diff-filter=U >&2
  exit 1
fi
if grep -nE '^(<<<<<<<|>>>>>>>|=======$)' CHANGELOG.md >/dev/null 2>&1; then
  die "CHANGELOG.md has conflict markers; fix them and amend the merge"
fi
dup=$(awk '/^## /{sec=$0} /^### /{k=sec"|"$0; if (seen[k]++) print NR": "$0}' CHANGELOG.md)
[ -z "$dup" ] || printf 'merge-agent: warning: repeated CHANGELOG heading (union merge); join the sections:\n%s\n' "$dup" >&2

# 3. Local golden outputs (gitignored, so the merge does not bring them).
if [ -n "$wt" ]; then
  for d in "$wt"/testdata/golden/local-*/; do
    [ -d "$d" ] || continue
    name=$(basename "$d")
    [ -d "$root/testdata/golden/$name" ] || continue
    for f in "$d"*.json; do
      [ -f "$f" ] || continue
      cmp -s "$f" "$root/testdata/golden/$name/$(basename "$f")" && continue
      cp "$f" "$root/testdata/golden/$name/" && echo "copied local golden: $name/$(basename "$f")"
    done
  done
fi

# 3b. Scan for the coordinator: files changed (compare with "Files you own" in the brief) and
# removed tests. Fewer #[test] lines after the merge stops the script (--allow-test-removal).
echo "== files changed by the merge (compare with the brief):"
git diff --name-status ORIG_HEAD HEAD | head -n 60
removed=$(git diff ORIG_HEAD HEAD -- '*.rs' | grep -cE '^-[[:space:]]*#\[(test|tokio::test)' || true)
added=$(git diff ORIG_HEAD HEAD -- '*.rs' | grep -cE '^\+[[:space:]]*#\[(test|tokio::test)' || true)
if [ "$removed" -gt "$added" ] && [ "$allow_test_removal" = no ]; then
  echo "merge-agent: the merge removes $removed test attributes and adds $added. Not pushed." >&2
  echo "merge-agent: undo with: git reset --merge ORIG_HEAD; or rerun with --allow-test-removal if the owner agrees" >&2
  exit 1
fi

# 4. CI (skipped with --no-ci: the series runs it once with --finish).
if [ "$ci" = no ]; then
  echo "== merged without CI (--no-ci). Merge the next branch the same way, then: sh .claude/skills/merge-agent/merge.sh --finish"
  exit 0
fi
if ! run_ci; then
  echo "merge-agent: fix it on master, or undo with: git reset --merge ORIG_HEAD" >&2
  exit 1
fi

# 5. Push.
if [ "$push" = no ]; then echo "== merged and CI green; not pushed (--no-push)"; exit 0; fi
git push origin master

# 6. Clean up.
if [ "$keep" = no ] && [ -n "$wt" ]; then
  git worktree remove "$wt" && echo "removed worktree $wt"
  git branch -d "$branch"
fi
echo "== done: $branch merged, CI green, pushed"

#!/bin/sh
# Remote CI slot, client side (docs/ops/ci-slot.md): the full checks of scripts/ci.sh --docker
# for the committed HEAD, on another machine.
#   CI_HOST=<ssh alias> ops/ci-slot/run.sh          # FULL=1 also runs the no-feature tests
# Sends `git archive HEAD` (tracked files only: no local fixtures, no .env) over ssh. Any failure,
# an ssh failure too, gives a non-zero exit: a red result, never a green one.
set -eu
host=${CI_HOST:?set CI_HOST to the ssh alias of the CI user on the slot host}
cd "$(git rev-parse --show-toplevel)"
rev=$(git rev-parse HEAD)
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "note: uncommitted changes are not sent; the slot checks $rev"
fi
# The copy on the slot has no git data: check the commit trailers here, as ci.sh --docker does.
base=
for ref in origin/master master; do
  if base=$(git merge-base "$ref" HEAD 2>/dev/null); then break; fi
done
[ -n "$base" ] || { echo "FAIL: no origin/master or master to check the commit trailers against"; exit 1; }
echo "== commit trailers ($base..HEAD, here)"
python3 tools/check-trailers.py "$base..HEAD"
echo "== remote CI on $host for $rev"
start=$(date +%s)
rc=0
git archive --format=tar "$rev" |
  ssh -o BatchMode=yes -o ServerAliveInterval=30 -o ServerAliveCountMax=4 "$host" \
    ci-slot/remote.sh "$rev" ${FULL:+full} || rc=$?
echo "== remote CI on $host: exit $rc after $(($(date +%s) - start)) s"
exit "$rc"

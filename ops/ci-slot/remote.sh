#!/bin/sh
# Remote CI slot, host side (docs/ops/ci-slot.md). Runs as the CI user from the installed copy
# (~/ci-slot/), never from the tree it checks: a branch cannot change its own isolation.
#   git archive HEAD | ssh <host> ci-slot/remote.sh <commit> [full]     (ops/ci-slot/run.sh does this)
# Reads the tar of the tree on stdin, waits for the host's slot lock (one heavy Rust job per
# machine, shared with other projects), checks the isolation, then runs the checks of
# scripts/ci.sh --docker in one container. The exit status is the status of the checks.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"
load_conf
slot_is_on || die "the slot is off on this host (ci-slot/slot.sh on)"

rev=${1:?usage: remote.sh <commit> [full]}
case "$rev" in *[!0-9a-f]* | "") die "not a commit id: $rev" ;; esac
full=
case "${2:-}" in full) full=1 ;; "") ;; *) die "second argument must be 'full' or nothing" ;; esac

mkdir -p "$WORK_DIR"
work=$(mktemp -d "$WORK_DIR/linkwatch.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM HUP
tar -x -C "$work" -f -
chmod -R a+rX "$work"
say "tree $rev in $work"

[ -r "$SLOT_LOCK" ] || die "no slot lock $SLOT_LOCK (owner step, docs/ops/ci-slot.md)"
exec 9<"$SLOT_LOCK"
if ! flock -n 9; then
  say "waiting for the slot lock $SLOT_LOCK (another CI job runs here; at most $LOCK_WAIT s)"
  flock -w "$LOCK_WAIT" 9 || die "the slot lock stayed busy for $LOCK_WAIT s"
fi
slot_is_on || die "the slot was turned off while this job waited"
start=$(date +%s)

preflight
mounts="-v $work:/repo:ro,Z -v $VOL_TARGET:/target -v $VOL_CARGO:/root/.cargo/registry"
say "hygiene tools (cached in volume $VOL_TARGET)"
# shellcheck disable=SC2086 # mounts is a list of words on purpose
ci_container $mounts "$IMAGE" sh /repo/scripts/install-ci-tools.sh /target/tools/bin ||
  die "the hygiene tools did not install"
rc=0
# shellcheck disable=SC2086
ci_container $mounts -e CARGO_TARGET_DIR=/target -e CARGO_BUILD_JOBS="$JOBS" \
  -e CARGO_INCREMENTAL=0 -e CI_TRAILERS_ON_HOST=1 -e CI_HOST_SKIPS=0 -e FULL="$full" \
  "$IMAGE" sh /repo/scripts/ci.sh --in-copy || rc=$?
# Bounded cache: above TARGET_CAP_MB the build output goes (the tools stay); the next job rebuilds.
# shellcheck disable=SC2086
ci_container $mounts -e CAP="${TARGET_CAP_MB:-12288}" "$IMAGE" sh -c '
  mb=$(du -sm /target | cut -f1); echo "ci-slot: target cache $mb MB (cap $CAP MB)"
  if [ "$mb" -gt "$CAP" ]; then find /target -mindepth 1 -maxdepth 1 ! -name tools -exec rm -rf {} +; echo "ci-slot: target cache cleared"; fi' ||
  say "the cache size check failed (the result above stands)"
say "commit $rev: exit $rc after $(($(date +%s) - start)) s in the slot"
exit "$rc"

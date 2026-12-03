#!/bin/sh
# Remote CI slot: the one switch (docs/ops/ci-slot.md). Runs on the CI host as the CI user.
#   ci-slot/slot.sh on        check everything, then accept jobs
#   ci-slot/slot.sh off       refuse new jobs, stop every CI container (all projects), delete copies
#   ci-slot/slot.sh off --purge   also delete the caches, the image and the slot network
#   ci-slot/slot.sh status
# Nothing here needs sudo, and nothing stays running when the slot is idle: there is no daemon
# and no runner. "off" leaves no CI process; "off --purge" also returns the disk space.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"
load_conf

ci_containers() { "$ENGINE" ps -q --filter "label=$LABEL_KEY"; }

network_needed() { [ "$ENGINE" = docker ] && [ "$NETWORK" != bridge ] && [ "$NETWORK" != host ]; }

slot_on() {
  "$ENGINE" version >/dev/null 2>&1 || die "$ENGINE does not answer for user $(id -un)"
  "$ENGINE" image inspect "$IMAGE" >/dev/null 2>&1 || die "no image $IMAGE (owner step: load it)"
  [ -r "$SLOT_LOCK" ] || die "no slot lock $SLOT_LOCK (owner step)"
  [ "$NETWORK" != host ] || die "NETWORK=host gives the container the LAN"
  if network_needed && ! "$ENGINE" network inspect "$NETWORK" >/dev/null 2>&1; then
    : "${SUBNET:?set SUBNET in slot.conf: the subnet of the firewall rules}"
    "$ENGINE" network create --subnet "$SUBNET" --label "$LABEL_KEY=linkwatch" "$NETWORK" >/dev/null
    say "created network $NETWORK ($SUBNET)"
  fi
  preflight
  mkdir -p "$CONF_DIR"
  : >"$ON_FLAG"
  say "on: jobs accepted (CPUs $CPUSET, memory $MEMORY, $JOBS jobs, lock $SLOT_LOCK)"
}

slot_off() {
  rm -f "$ON_FLAG"
  ids=$(ci_containers)
  if [ -n "$ids" ]; then
    say "stopping CI containers: $(echo "$ids" | tr '\n' ' ')"
    # shellcheck disable=SC2086
    "$ENGINE" stop -t 10 $ids >/dev/null
  fi
  rm -rf "$WORK_DIR"/linkwatch.*
  if [ "${1:-}" = --purge ]; then
    "$ENGINE" volume rm -f "$VOL_TARGET" "$VOL_CARGO" >/dev/null 2>&1 || true
    "$ENGINE" image rm "$IMAGE" >/dev/null 2>&1 || say "image $IMAGE kept (another project uses it?)"
    if network_needed; then "$ENGINE" network rm "$NETWORK" >/dev/null 2>&1 || true; fi
    say "purged: volumes $VOL_TARGET $VOL_CARGO, image $IMAGE, network"
  fi
  left=$(ci_containers)
  [ -z "$left" ] || die "CI containers still run: $left"
  say "off: no CI container runs; new jobs are refused"
}

slot_status() {
  if slot_is_on; then say "state: on"; else say "state: off"; fi
  ids=$(ci_containers)
  say "CI containers: ${ids:-none}"
  if [ -r "$SLOT_LOCK" ]; then
    if flock -n "$SLOT_LOCK" true; then say "slot lock: free"; else say "slot lock: busy"; fi
  else
    say "slot lock: missing ($SLOT_LOCK)"
  fi
  for v in "$VOL_TARGET" "$VOL_CARGO"; do
    if "$ENGINE" volume inspect "$v" >/dev/null 2>&1; then say "volume $v: present"; else say "volume $v: none"; fi
  done
}

case "${1:-}" in
  on) slot_on ;;
  off) slot_off "${2:-}" ;;
  status) slot_status ;;
  *) die "usage: slot.sh on | off [--purge] | status" ;;
esac

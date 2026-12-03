#!/bin/sh
# Forced command of the CI key (docs/ops/ci-slot.md): the key may run only the slot.
# In ~/.ssh/authorized_keys of the CI user:
#   restrict,command="ci-slot/ssh-gate.sh" ssh-ed25519 AAAA... ci-client
# "restrict" turns off port forwarding, agent forwarding and a terminal: the key opens no tunnel
# into the LAN.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
set -f
# shellcheck disable=SC2086 # split the original command into words; no glob, no eval
set -- ${SSH_ORIGINAL_COMMAND:-}
case "${1:-}" in
  ci-slot/remote.sh) shift; exec sh "$here/remote.sh" "$@" ;;
  ci-slot/slot.sh)
    [ "${2:-}" = status ] || { echo "ci-slot: only 'slot.sh status' over this key" >&2; exit 1; }
    exec sh "$here/slot.sh" status ;;
  *) echo "ci-slot: not allowed over this key: ${SSH_ORIGINAL_COMMAND:-<shell>}" >&2; exit 1 ;;
esac

# Shared functions of the remote CI slot (docs/ops/ci-slot.md). Sourced by remote.sh and slot.sh
# on the CI host, as the CI user. POSIX sh.

CONF_DIR=${CI_SLOT_CONF_DIR:-$HOME/.config/ci-slot}
ON_FLAG=$CONF_DIR/linkwatch.on
# Every CI container of every project on the host carries this label key; slot.sh off stops them all.
LABEL_KEY=ci-slot

say() { printf 'ci-slot: %s\n' "$*"; }
die() { printf 'ci-slot: FAIL: %s\n' "$*" >&2; exit 1; }

load_conf() {
  conf=$CONF_DIR/slot.conf
  [ -f "$conf" ] || die "no $conf (copy ops/ci-slot/slot.conf.example there and edit it)"
  # shellcheck disable=SC1090
  . "$conf"
  : "${ENGINE:?} ${IMAGE:?} ${CPUSET:?} ${CPU_MODE:?} ${JOBS:?} ${MEMORY:?} ${NETWORK:?}"
  : "${SLOT_LOCK:?} ${LOCK_WAIT:?} ${VOL_TARGET:?} ${VOL_CARGO:?} ${WORK_DIR:?} ${PROBE_INTERNET:?}"
  FORBIDDEN_CPUS=${FORBIDDEN_CPUS:-} DNS=${DNS:-} PROBE_LAN=${PROBE_LAN:-}
  case "$ENGINE" in docker | podman) ;; *) die "ENGINE must be docker or podman, not $ENGINE" ;; esac
  case "$CPU_MODE" in cgroup | taskset) ;; *) die "CPU_MODE must be cgroup or taskset" ;; esac
  case "$PROBE_LAN" in *"<"*) die "PROBE_LAN still holds a placeholder: edit $conf" ;; esac
}

# `engine run` with the CPU limit of CPU_MODE.
engine_run() {
  if [ "$CPU_MODE" = taskset ]; then
    taskset -c "$CPUSET" "$ENGINE" run "$@"
  else
    "$ENGINE" run --cpuset-cpus "$CPUSET" "$@"
  fi
}

# A CI container: no extra privileges, capped memory and processes, the slot network, public DNS.
# CHOWN, DAC_OVERRIDE and FOWNER stay: scripts/ci.sh copies the tree as root inside the container.
ci_container() {
  dns_flags=
  for d in $DNS; do dns_flags="$dns_flags --dns $d"; done
  # shellcheck disable=SC2086 # dns_flags is a list of words on purpose
  engine_run --rm --label "$LABEL_KEY=linkwatch" --memory "$MEMORY" --memory-swap "$MEMORY" \
    --pids-limit 4096 --cap-drop ALL --cap-add CHOWN --cap-add DAC_OVERRIDE --cap-add FOWNER \
    --security-opt no-new-privileges --network "$NETWORK" $dns_flags "$@"
}

# Expands a CPU list such as "0-1,6" to "0 1 6".
cpu_list() {
  printf '%s\n' "$1" | tr ',' '\n' | awk -F- 'NF { lo = $1; hi = (NF > 1 ? $2 : $1); for (c = lo; c <= hi; c++) printf "%d ", c }'
}

# Runs the isolation probes in a CI container: no LAN target may accept a TCP connection, the
# internet must answer, and no forbidden CPU may be in the container's allowed list. A LAN target
# is an open port (the owner checks that it answers from the host), so "no connection" means the
# firewall stopped it, whether the drop shows as a time-out or as a reset.
preflight() {
  lan=$PROBE_LAN
  [ -n "$lan" ] || die "PROBE_LAN is empty: name at least the router and this host (host:port of an open port)"
  out=$(ci_container -e LAN="$lan" -e NET="$PROBE_INTERNET" "$IMAGE" sh -c '
    rc=0
    for hp in $LAN; do
      if timeout 4 bash -c "exec 3<>/dev/tcp/${hp%:*}/${hp##*:}" 2>/dev/null; then
        echo "LAN target $hp accepted a connection: the firewall is not active"; rc=1
      fi
    done
    curl -fsS -o /dev/null -m 15 "$NET" || { echo "no internet: $NET"; rc=1; }
    echo "cpus $(sed -n "s/^Cpus_allowed_list:[[:space:]]*//p" /proc/self/status)"
    exit $rc') || { printf '%s\n' "$out"; die "isolation probe failed"; }
  allowed=$(printf '%s\n' "$out" | sed -n 's/^cpus //p')
  [ -n "$allowed" ] || die "the probe printed no CPU list"
  for c in $(cpu_list "$allowed"); do
    for f in $(cpu_list "$FORBIDDEN_CPUS"); do
      [ "$c" != "$f" ] || die "the container may run on forbidden CPU $f (allowed: $allowed); check CPUSET and CPU_MODE"
    done
  done
  say "isolation ok: LAN closed ($lan), internet open, CPUs $allowed"
}

slot_is_on() { [ -f "$ON_FLAG" ]; }

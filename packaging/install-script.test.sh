#!/bin/sh
# Table test of deploy/install.sh (task 0534): it makes the system user, changes no other group, and
# enables the service but does not start it.
#   sh packaging/install-script.test.sh [install.sh]   (default: deploy/install.sh)
# Runs as any user, on Linux or macOS: it runs a copy with /etc and /usr/local below a temporary
# folder, and the system commands are stubs.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
script=${1:-$root/deploy/install.sh}
. "$root/packaging/user-tools.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "install-script.test: FAIL: $*"; fail=1; }

mkdir -p "$work/bin" "$work/tree/packaging"
cp -R "$root/deploy" "$work/tree/deploy"
cp "$root/packaging/linkwatch.toml" "$work/tree/packaging/"
sed "s#/etc/#$work/root/etc/#g; s#/usr/local/#$work/root/usr/local/#g" "$script" > "$work/tree/deploy/install.sh"
printf '#!/bin/sh\nexit 0\n' > "$work/linkwatch"; chmod +x "$work/linkwatch"

# Every command that changes the system logs its name and arguments.
user_tools "$work/bin" "$work/users.log"
for c in chgrp sysctl systemctl; do
  printf '#!/bin/sh\necho "%s $*" >> "%s/log"\n' "$c" "$work" > "$work/bin/$c"
done
printf '#!/bin/sh\nif [ "$1" = -u ]; then echo 0; else [ -e "%s/user" ]; fi\n' "$work" > "$work/bin/id"
# Each group but linkwatch exists.
printf '#!/bin/sh\n[ "$2" != linkwatch ] || [ -e "%s/group" ]\n' "$work" > "$work/bin/getent"
# The real install without the group, which this host does not have.
cat > "$work/bin/install" <<'STUB'
#!/bin/sh
a=
while [ $# -gt 0 ]; do case $1 in -g) shift ;; *) a="$a $1" ;; esac; shift; done
exec /usr/bin/install $a
STUB
chmod +x "$work"/bin/*

# Rows: user before | group linkwatch before | want the arguments of useradd; no other user or group call
while IFS='|' read -r user group want; do
  rm -rf "${work:?}/root" "${work:?}/user" "${work:?}/group"
  mkdir -p "$work/root/etc/sysctl.d" "$work/root/etc/systemd/system" "$work/root/usr/local/bin"
  [ "$user" = absent ] || : > "$work/user"
  [ "$group" = absent ] || : > "$work/group"
  : > "$work/log"; : > "$work/users.log"
  row="user $user, group $group"
  PATH="$work/bin:$PATH" sh "$work/tree/deploy/install.sh" "$work/linkwatch" > "$work/out" 2>&1 \
    || bad "$row: exit $?: $(cat "$work/out")"
  [ -z "$want" ] || want="useradd --system $want --no-create-home --shell /usr/sbin/nologin linkwatch"
  [ "$(cat "$work/users.log")" = "$want" ] || bad "$row: user and group calls: '$(cat "$work/users.log")', want '$want'"
  unit=$work/root/etc/systemd/system/linkwatch.service
  [ -s "$unit" ] || bad "$row: no unit $unit"
  [ -z "$(unit_netdev "$unit")" ] || bad "$row: the unit names the group netdev: $(unit_netdev "$unit")"
  grep -qx 'systemctl enable linkwatch.service' "$work/log" || bad "$row: the service is not enabled"
  ! grep -qE '^systemctl .*(start|--now)' "$work/log" || bad "$row: the script starts the service"
done <<'TABLE'
absent|absent|--user-group
absent|exists|--gid linkwatch
exists|exists|
TABLE
# The uninstall keeps the user, and says so.
: > "$work/users.log"
PATH="$work/bin:$PATH" sh "$work/tree/deploy/install.sh" --uninstall > "$work/out" 2>&1 || bad "--uninstall: exit $?"
grep -q "the user linkwatch kept" "$work/out" || bad "--uninstall does not say that the user stays"
[ ! -s "$work/users.log" ] || bad "--uninstall: user and group calls: $(cat "$work/users.log")"

[ "$fail" = 0 ] && echo "install-script.test: OK"
exit "$fail"

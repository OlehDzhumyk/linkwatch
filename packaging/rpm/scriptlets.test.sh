#!/bin/sh
# Table test of the .rpm scriptlets with the arguments that rpm gives them. The rules of the
# shared script bodies are in packaging/deb/maintainer.test.sh; this test is about the argument:
# only a first install makes the token; an upgrade or a reinstall keeps token, config and data;
# a removal stops the service and keeps token, config and data; an install after a removal brings
# the saved config back and makes no token.
#   sh packaging/rpm/scriptlets.test.sh <folder with pre, post, preun, postun>
# System commands are stubs; files are below a temporary root (LINKWATCH_TEST_ROOT). preun
# acts only on a host with systemd, so its argument is read through a stub systemctl there.
set -eu
dir=${1:?folder with the scriptlets pre, post, preun, postun}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "scriptlets.test: FAIL: $*"; fail=1; }

etc=$work/root/etc/linkwatch
data=$work/root/var/lib/linkwatch
mkdir -p "$work/bin" "$etc" "$work/root/usr/bin"
for c in getent adduser useradd deluser userdel chgrp chown sysctl; do
  printf '#!/bin/sh\nexit 0\n' > "$work/bin/$c"
  chmod +x "$work/bin/$c"
done
# Each tool that changes a group logs its call; the end of this test wants none (task 0534).
for c in usermod groupadd addgroup groupmod gpasswd; do
  printf '#!/bin/sh\necho "%s $*" >> "%s/group.log"\n' "$c" "$work" > "$work/bin/$c"
  chmod +x "$work/bin/$c"
done
printf '#!/bin/sh\necho "$*" >> "%s/systemctl.log"\n' "$work" > "$work/bin/systemctl"
chmod +x "$work/bin/systemctl"
cat > "$work/root/usr/bin/linkwatch" <<'BIN'
#!/bin/sh
echo secret > "$LINKWATCH_TEST_ROOT/etc/linkwatch/web-credentials.toml"
BIN
chmod +x "$work/root/usr/bin/linkwatch"
run() { # scriptlet count
  PATH="$work/bin:$PATH" LINKWATCH_TEST_ROOT="$work/root" sh "$dir/$1" "$2" > "$work/out" 2>&1 || bad "$1 $2 exited $?"
}
token=$etc/web-credentials.toml
echo edited > "$etc/linkwatch.toml"

run post 1
[ -e "$token" ] || bad "first install (post 1) made no token file"
rm -f "$token"
run post 2
[ ! -e "$token" ] || bad "upgrade or reinstall (post 2) made a token file"

mkdir -p "$data"; echo keep > "$data/session.jsonl"; echo old > "$token"
for step in "preun 1" "postun 1" "preun 0" "postun 0"; do
  run ${step% *} ${step#* }
  [ "$(cat "$token" 2>/dev/null)" = old ] || bad "$step changed or deleted the token file"
  [ "$(cat "$etc/linkwatch.toml" 2>/dev/null)" = edited ] || bad "$step changed or deleted the config"
  [ "$(cat "$data/session.jsonl" 2>/dev/null)" = keep ] || bad "$step deleted the recorded data"
done
# $work/out is of the removal (postun 0): rpm took the sysctl file away and has no purge.
grep -q '90-linkwatch.conf is removed' "$work/out" || bad "postun 0 does not say that the sysctl file is removed"
! grep -q 'purge' "$work/out" || bad "postun 0 names a purge, which rpm does not have"

# Install: pre, then rpm unpacks (the default config lands, or .rpmnew beside an existing one),
# then post. Rows: count | config before the install | want config | want token file (yes/no)
conf=$etc/linkwatch.toml
while IFS='|' read -r count before want want_token; do
  rm -f "$conf" "$conf.rpmnew" "$token"
  echo saved > "$conf.rpmsave"
  [ -z "$before" ] || echo "$before" > "$conf"
  run pre "$count"
  if [ -e "$conf" ]; then echo default > "$conf.rpmnew"; else echo default > "$conf"; fi
  run post "$count"
  row="install $count with .rpmsave, config before '$before'"
  got_token=no; [ ! -e "$token" ] || got_token=yes
  [ "$(cat "$conf")" = "$want" ] || bad "$row: config is '$(cat "$conf")', want '$want'"
  [ "$got_token" = "$want_token" ] || bad "$row: token file $got_token, want $want_token"
  [ ! -e "$etc/.restore-config" ] || bad "$row: the marker file stays"
  if [ "$want" = saved ]; then
    [ "$(cat "$conf.rpmnew" 2>/dev/null)" = default ] || bad "$row: the default config is not in .rpmnew"
  else
    [ "$(cat "$conf.rpmsave" 2>/dev/null)" = saved ] || bad "$row: .rpmsave is gone"
  fi
done <<'TABLE'
1||saved|no
1|by-hand|by-hand|yes
2|edited|edited|no
TABLE

# The sysctl file (task 0597). rpm unpacks a deleted config file again; the scriptlets take it away at
# an upgrade, but not at an install. Rows: count | file before | want file after
sysctl_file=$work/root/etc/sysctl.d/90-linkwatch.conf
mkdir -p "${sysctl_file%/*}"
rm -f "$conf.rpmsave"
while IFS='|' read -r count before want; do
  rm -f "$sysctl_file"; [ "$before" = none ] || echo "$before" > "$sysctl_file"
  run pre "$count"
  [ -e "$sysctl_file" ] || echo default > "$sysctl_file"
  run post "$count"
  got=$(cat "$sysctl_file" 2>/dev/null || echo none)
  [ "$got" = "$want" ] || bad "post $count, sysctl file before '$before': after '$got', want '$want'"
done <<'TABLE'
1|none|default
2|none|none
2|edited|edited
TABLE
[ -z "$(ls -A "$etc" | grep '^\.' || true)" ] || bad "a marker file stays: $(ls -A "$etc")"

# Enable (task 0597): the count reaches preinst as install or upgrade.
mkdir -p "$work/root/run/systemd/system"
for count in 1 2; do
  : > "$work/systemctl.log"; run pre "$count"; run post "$count"
  got=no; ! grep -q '^enable ' "$work/systemctl.log" || got=yes
  want=yes; [ "$count" = 1 ] || want=no
  [ "$got" = "$want" ] || bad "post $count enables the service: $got, want $want"
  ! grep -q -- '--now' "$work/systemctl.log" || bad "post $count starts the service"
done
# An install whose %post did not run leaves the note of preinst: a later upgrade enables nothing.
run pre 1
: > "$work/systemctl.log"; run pre 2; run post 2
! grep -q '^enable ' "$work/systemctl.log" || bad "an old note of preinst: the upgrade enables the service"
rm -rf "$work/root/run"

if [ -d /run/systemd/system ]; then
  : > "$work/systemctl.log"; run preun 1
  ! grep -q '^stop' "$work/systemctl.log" || bad "upgrade (preun 1) stopped the service"
  run preun 0
  grep -qx 'stop linkwatch.service' "$work/systemctl.log" || bad "removal (preun 0) did not stop the service"
fi

[ ! -e "$work/group.log" ] || bad "a scriptlet changed a group: $(cat "$work/group.log")"

[ "$fail" = 0 ] && echo "scriptlets.test: OK"
exit "$fail"

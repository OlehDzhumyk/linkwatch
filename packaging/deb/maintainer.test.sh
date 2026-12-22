#!/bin/sh
# Table test of the web token file in the maintainer scripts (task 0440, docs/design/web-token.md §4,
# §8): postinst `configure` with $2 empty makes the file once and keeps it; $2 set (upgrade,
# reconfigure, install after remove) makes nothing; no run prints the secret; the postinst never
# fails for the token; postrm purge deletes the file, remove keeps it. Task 0514: postinst `configure`
# makes the data dir /var/lib/linkwatch (linkwatch:linkwatch, 0750) when it is missing, and never
# touches one that exists; postrm purge keeps it. Task 0526: the next steps when the service does
# not run, one line when sysctl fails, and a true line about the sysctl file at remove and purge. Task 0597: only a new
# install enables the service; the lines name the state that systemd reports; a group that exists.
# Task 0534: each run compares the calls that change a user or a group; the unit does not name netdev.
#   sh packaging/deb/maintainer.test.sh [directory with preinst, postinst and postrm] [unit]
#   (default: this directory and deploy/linkwatch.service)
# Runs as any user, on Linux or macOS: system commands are stubs, files live under a temporary
# root (LINKWATCH_TEST_ROOT). The mode 0640 and the group are the binary's work (its own tests).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dir=${1:-$here}
unit=${2:-$here/../../deploy/linkwatch.service}
. "$here/../user-tools.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "maintainer.test: FAIL: $*"; fail=1; }

mkdir -p "$work/bin" "$work/root/etc/linkwatch" "$work/root/usr/bin"
for c in getent chgrp sysctl systemctl; do
  printf '#!/bin/sh\nexit 0\n' > "$work/bin/$c"
  chmod +x "$work/bin/$c"
done
# chown is a stub that logs its arguments (the test runs as any user); the mode is real.
printf '#!/bin/sh\necho "$*" >> "%s/chown.log"\nexit 0\n' "$work" > "$work/bin/chown"
chmod +x "$work/bin/chown"
# The stub getent says that the user and each group exist, so a script has no reason for such a call.
user_tools "$work/bin" "$work/users.log"
want_users=
file=$work/root/etc/linkwatch/web-credentials.toml
: > "$work/root/etc/linkwatch/linkwatch.toml"
# The binary: `web token --new --yes --quiet` writes a new random secret. It also prints the
# secret on stdout and stderr, so the test sees whether the postinst lets any output through.
good_bin() {
  cat > "$work/root/usr/bin/linkwatch" <<'BIN'
#!/bin/sh
case "$*" in *"web token --new --yes --quiet"*) ;; *) exit 2 ;; esac
s=SECRETVALUE$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
printf 'version = 1\nsecret = "%s"\n' "$s" > "$LINKWATCH_TEST_ROOT/etc/linkwatch/web-credentials.toml"
echo "Token: $s"
echo "Token: $s" >&2
BIN
  chmod +x "$work/root/usr/bin/linkwatch"
}
# script arg1 arg2: runs it, output in $work/out; fails the test on a non-zero exit, and on each call
# that changes a user or a group and is not in $want_users.
run() {
  : > "$work/users.log"
  PATH="$work/bin:$PATH" LINKWATCH_TEST_ROOT="$work/root" sh "$dir/$1" "$2" "$3" > "$work/out" 2>&1 || bad "$1 $2 '$3' exited $?"
  if grep -q SECRETVALUE "$work/out"; then bad "$1 $2 '$3' printed the secret"; fi
  [ "$(cat "$work/users.log")" = "$want_users" ] || bad "$1 $2 '$3': user and group calls: '$(cat "$work/users.log")', want '$want_users'"
}
secret() { sed -n 's/^secret = "\(.*\)"$/\1/p' "$file" 2>/dev/null || true; }

good_bin
run postinst configure ""
first=$(secret)
[ -n "$first" ] || bad "first install: no token file"
grep -q "sudo linkwatch web token" "$work/out" || bad "first install: the output does not name sudo linkwatch web token"

run postinst configure ""
[ "$(secret)" = "$first" ] || bad "a second first-install run changed the secret"

rm -f "$file"
for v in 0.13.0 1.0.0; do
  run postinst configure "$v"
  [ ! -e "$file" ] || bad "postinst configure $v (upgrade, reconfigure, install after remove) made a token file"
done

printf '#!/bin/sh\nexit 1\n' > "$work/root/usr/bin/linkwatch"
run postinst configure ""
[ ! -e "$file" ] || bad "a failed binary left a token file"
grep -q "sudo linkwatch web token" "$work/out" || bad "a failed binary: the output does not name sudo linkwatch web token"

# A token in the config: the real binary refuses --new (exit 1), so the postinst may not advise it.
printf '[web]\ntoken = "config-token-0123456789"\n' > "$work/root/etc/linkwatch/linkwatch.toml"
run postinst configure ""
[ ! -e "$file" ] || bad "config token: a token file was made"
if grep -q -- "--new" "$work/out"; then bad "config token: the output advises --new, which fails with a config token"; fi
: > "$work/root/etc/linkwatch/linkwatch.toml"

# Data dir (task 0514): the check that postinst prints runs as linkwatch before the first start, and
# the unit makes the dir only at the first start. State table (dir x $2):
#   missing, $2 empty  -> made, 0750, chown linkwatch:linkwatch (first install)
#   missing, $2 set    -> made the same way (heals an install after remove)
#   exists,  any $2    -> nothing: no chown, no chmod, the content stays
data=$work/root/var/lib/linkwatch
mode() { ls -ld "$1" 2>/dev/null | cut -c1-10; }
good_bin
for v in "" 1.0.0; do
  rm -rf "$work/root/var"; : > "$work/chown.log"
  run postinst configure "$v"
  [ -d "$data" ] || bad "data dir missing, \$2='$v': postinst made no data dir"
  [ "$(mode "$data")" = "drwxr-x---" ] || bad "data dir missing, \$2='$v': mode is $(mode "$data"), want drwxr-x---"
  grep -qx "linkwatch:linkwatch $data" "$work/chown.log" || bad "data dir missing, \$2='$v': no chown linkwatch:linkwatch on the data dir"
done
for v in "" 1.0.0; do
  mkdir -p "$data"; chmod 0755 "$data"; echo keep > "$data/session.jsonl"; : > "$work/chown.log"
  run postinst configure "$v"
  [ "$(cat "$data/session.jsonl" 2>/dev/null)" = keep ] || bad "data dir exists, \$2='$v': the content changed"
  [ "$(mode "$data")" = "drwxr-xr-x" ] || bad "data dir exists, \$2='$v': the mode changed to $(mode "$data")"
  ! grep -q "$data" "$work/chown.log" || bad "data dir exists, \$2='$v': chown touched it: $(cat "$work/chown.log")"
done
# Making the dir fails (the parent is a file): one line, the exit stays 0 (run checks the exit).
rm -rf "$work/root/var"; mkdir "$work/root/var"; : > "$work/root/var/lib"
run postinst configure ""
grep -q "linkwatch: could not make /var/lib/linkwatch" "$work/out" || bad "data dir failure: no one-line message"
rm -rf "$work/root/var"
# postrm purge keeps the recorded data.
mkdir -p "$data"; echo keep > "$data/session.jsonl"
run postrm purge ""
[ "$(cat "$data/session.jsonl" 2>/dev/null)" = keep ] || bad "postrm purge deleted the recorded data"

good_bin
run postinst configure ""
run postrm remove ""
[ -e "$file" ] || bad "postrm remove deleted the token file (only purge may)"
: > "$work/root/etc/linkwatch/.web-credentials.toml.new"
rm -f "$work/root/etc/linkwatch/linkwatch.toml"
run postrm purge ""
[ ! -e "$file" ] && [ ! -e "$work/root/etc/linkwatch/.web-credentials.toml.new" ] || bad "postrm purge left the token file"

# The user (task 0597). No user: adduser makes it, or useradd when adduser fails (Fedora has none).
# useradd gets --user-group only without the group. Rows: adduser | group linkwatch | want of useradd
while IFS='|' read -r tool group want; do
  rm -f "$work/users.log.no-adduser"; [ "$tool" = works ] || : > "$work/users.log.no-adduser"
  # Each other group exists, also netdev.
  code=2; [ "$group" = absent ] || code=0
  printf '#!/bin/sh\ncase "$1 $2" in "group linkwatch") exit %s ;; group*) exit 0 ;; esac\nexit 2\n' "$code" > "$work/bin/getent"
  want_users="adduser --system --group --no-create-home --home /var/lib/linkwatch --quiet linkwatch"
  [ -z "$want" ] || want_users="$want_users
useradd --system $want --no-create-home --home-dir /var/lib/linkwatch --shell /usr/sbin/nologin linkwatch"
  run postinst configure ""
done <<'TABLE'
works|absent|
fails|absent|--user-group
fails|exists|--gid linkwatch
TABLE
want_users=
rm -f "$work/users.log.no-adduser"
printf '#!/bin/sh\nexit 0\n' > "$work/bin/getent"

# Next steps (task 0526) on a host with systemd. The stub service: `active` exists = it runs;
# try-restart keeps that state, or with `restart-fails` ends it and fails.
#   $2    | service before | restart | want steps | want the journalctl line
mkdir -p "$work/root/run/systemd/system"
cat > "$work/bin/systemctl" <<STUB
#!/bin/sh
echo "\$*" >> "$work/systemctl.log"
case \$1 in
  try-restart)
    [ -e "$work/active" ] || exit 0
    [ ! -e "$work/restart-fails" ] || { rm "$work/active"; exit 1; } ;;
  is-active) [ -e "$work/active" ] ;;
  daemon-reload) [ ! -e "$work/reload-fails" ] ;;
  is-enabled) cat "$work/enabled"; grep -qx enabled "$work/enabled" ;;
  enable) ! grep -qx masked "$work/enabled" || exit 1; echo enabled > "$work/enabled" ;;
esac
STUB
echo enabled > "$work/enabled"
while IFS='|' read -r v before restart steps journal; do
  rm -f "$work/active" "$work/restart-fails"; : > "$work/systemctl.log"
  [ "$before" = stopped ] || : > "$work/active"
  [ "$restart" = ok ] || : > "$work/restart-fails"
  run postinst configure "$v"
  row="next steps, \$2='$v', service $before, restart $restart"
  for line in "sudo linkwatch web token" "linkwatch.toml check" "sudo systemctl start linkwatch"; do
    got=no; ! grep -q "$line" "$work/out" || got=yes
    [ "$got" = "$steps" ] || bad "$row: line '$line' printed: $got, want $steps"
  done
  got=no; ! grep -q "journalctl -u linkwatch" "$work/out" || got=yes
  [ "$got" = "$journal" ] || bad "$row: journalctl line printed: $got, want $journal"
  ! grep -qE '^(start|restart) ' "$work/systemctl.log" || bad "$row: postinst started the service"
  [ -z "$v" ] || grep -qx 'try-restart linkwatch.service' "$work/systemctl.log" || bad "$row: no try-restart"
done <<'TABLE'
|stopped|ok|yes|no
1.0.0|stopped|ok|yes|no
1.0.0|runs|ok|no|no
1.0.0|runs|fails|yes|yes
TABLE
# Enable (task 0597). preinst runs first, as dpkg runs it. An install that stopped at the question
# about the config file is followed by `preinst upgrade`: the new install is still noted.
#   preinst calls | $2 | state before | want state | want in the output
note=$work/root/etc/linkwatch/.new-install
rm -f "$work/active"
while IFS='|' read -r pre v before want text; do
  echo "$before" > "$work/enabled"
  : > "$work/systemctl.log"
  for p in $pre; do run preinst "$p" "$v"; done
  run postinst configure "$v"
  row="enable, preinst $pre, \$2='$v', service $before"
  [ "$(cat "$work/enabled")" = "$want" ] || bad "$row: the service is $(cat "$work/enabled"), want $want"
  grep -qF "$text" "$work/out" || bad "$row: the output does not say '$text'"
  [ ! -e "$note" ] || bad "$row: the note of preinst stays"
  ! grep -q -- '--now' "$work/systemctl.log" || bad "$row: postinst starts the service: $(grep -- '--now' "$work/systemctl.log")"
done <<'TABLE'
install||disabled|enabled|installed and enabled, not started
install|1.0.0|disabled|enabled|the service does not run. Edit
install upgrade|1.0.0|disabled|enabled|the service does not run. Edit
upgrade|1.0.0|disabled|disabled|the service does not run (it is disabled). Edit
upgrade|1.0.0|enabled|enabled|the service does not run. Edit
install||masked|masked|installed and masked, not started
upgrade|1.0.0|masked|masked|then: sudo systemctl unmask linkwatch && sudo systemctl enable --now linkwatch
TABLE
# A masked service that runs: systemd does not restart it (try-restart exits 0), so one line says so.
rm -f "$work/restart-fails"; : > "$work/active"
for state in enabled masked; do
  echo "$state" > "$work/enabled"
  run postinst configure 1.0.0
  want=0; [ "$state" = enabled ] || want=1
  got=$(grep -c "masked, so it did not restart: the old version still runs" "$work/out" || true)
  [ "$got" = "$want" ] || bad "upgrade of a running $state service: the old-version line is printed $got times, want $want"
done
rm "$work/active"
# systemd refuses to read the units again: one line, and the install goes on to the enable.
echo disabled > "$work/enabled"; : > "$work/reload-fails"
run preinst install ""
run postinst configure ""
rm "$work/reload-fails"
grep -q "sudo systemctl daemon-reload" "$work/out" || bad "a failed daemon-reload: no line with the command"
[ "$(cat "$work/enabled")" = enabled ] || bad "a failed daemon-reload: the service is $(cat "$work/enabled"), want enabled"
# The note of preinst never goes through a link.
echo keep > "$work/victim"; ln -sf "$work/victim" "$note"
run preinst install ""
[ "$(cat "$work/victim")" = keep ] || bad "preinst wrote its note through a link"
[ -e "$note" ] && [ ! -L "$note" ] || bad "preinst: the note is still a link"
# systemd does not run (an image build): a new install is enabled, an upgrade changes nothing, and
# nothing talks to systemd.
mv "$work/root/run" "$work/root/run.off"
for p in install upgrade; do
  rm -f "$note"; echo disabled > "$work/enabled"; : > "$work/systemctl.log"
  run preinst "$p" ""
  run postinst configure ""
  want=; [ "$p" = upgrade ] || want="enable linkwatch.service"
  [ "$(cat "$work/systemctl.log")" = "$want" ] || bad "no systemd, preinst $p: systemctl got '$(cat "$work/systemctl.log")', want '$want'"
done
mv "$work/root/run.off" "$work/root/run"
for step in abort-install remove purge; do
  run preinst install ""
  run postrm "$step" ""
  [ ! -e "$note" ] || bad "postrm $step leaves the note of preinst"
done
rm -rf "$work/root/run"
mkdir -p "$work/root/etc/linkwatch"

# The sysctl file (task 0526). postinst: file | sysctl | want the line. No file: the admin removed it.
sysctl_file=$work/root/etc/sysctl.d/90-linkwatch.conf
mkdir -p "${sysctl_file%/*}"
want_line="linkwatch: could not apply the sysctl file; run sudo sysctl -p /etc/sysctl.d/90-linkwatch.conf, see docs/INSTALL.md"
while IFS='|' read -r file_state code want; do
  rm -f "$sysctl_file"; [ "$file_state" = none ] || : > "$sysctl_file"
  printf '#!/bin/sh\necho "permission denied" >&2\nexit %s\n' "$code" > "$work/bin/sysctl"
  run postinst configure 1.0.0
  got=$(grep -cxF "$want_line" "$work/out" || true)
  [ "$got" = "$want" ] || bad "sysctl exit $code, file $file_state: the line is printed $got times, want $want"
  ! grep -q "permission denied" "$work/out" || bad "sysctl exit $code: its own output is printed"
done <<'TABLE'
present|0|0
present|1|1
none|1|0
TABLE
# dpkg -r keeps the file (a conffile); dpkg -P deletes it before it runs `postrm purge`.
: > "$sysctl_file"
run postrm remove ""
grep -q "90-linkwatch.conf stays .* until purge" "$work/out" || bad "postrm remove does not say that the sysctl file stays until purge"
rm "$sysctl_file"
run postrm purge ""
grep -q "90-linkwatch.conf is removed; its values stay active until reboot" "$work/out" \
  || bad "postrm purge does not say that the sysctl file is removed and the values stay until reboot"

[ -s "$unit" ] || bad "no unit $unit"
[ -z "$(unit_netdev "$unit")" ] || bad "the unit names the group netdev: $(unit_netdev "$unit")"

[ "$fail" = 0 ] && echo "maintainer.test: OK"
exit "$fail"

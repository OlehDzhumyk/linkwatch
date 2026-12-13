#!/bin/sh
# Table test of the web token file in the maintainer scripts (task 0440, docs/design/web-token.md §4,
# §8): postinst `configure` with $2 empty makes the file once and keeps it; $2 set (upgrade,
# reconfigure, install after remove) makes nothing; no run prints the secret; the postinst never
# fails for the token; postrm purge deletes the file, remove keeps it. Task 0514: postinst `configure`
# makes the data dir /var/lib/linkwatch (linkwatch:linkwatch, 0750) when it is missing, and never
# touches one that exists; postrm purge keeps it.
#   sh packaging/deb/maintainer.test.sh [directory with postinst and postrm]   (default: this one)
# Runs as any user, on Linux or macOS: system commands are stubs, files live under a temporary
# root (LINKWATCH_TEST_ROOT). The mode 0640 and the group are the binary's work (its own tests).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dir=${1:-$here}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
bad() { echo "maintainer.test: FAIL: $*"; fail=1; }

mkdir -p "$work/bin" "$work/root/etc/linkwatch" "$work/root/usr/bin"
for c in getent adduser useradd deluser userdel chgrp sysctl systemctl; do
  printf '#!/bin/sh\nexit 0\n' > "$work/bin/$c"
  chmod +x "$work/bin/$c"
done
# chown is a stub that logs its arguments (the test runs as any user); the mode is real.
printf '#!/bin/sh\necho "$*" >> "%s/chown.log"\nexit 0\n' "$work" > "$work/bin/chown"
chmod +x "$work/bin/chown"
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
run() { # script arg1 arg2: runs it, output in $work/out; fails the test on a non-zero exit
  PATH="$work/bin:$PATH" LINKWATCH_TEST_ROOT="$work/root" sh "$dir/$1" "$2" "$3" > "$work/out" 2>&1 || bad "$1 $2 '$3' exited $?"
  if grep -q SECRETVALUE "$work/out"; then bad "$1 $2 '$3' printed the secret"; fi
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

[ "$fail" = 0 ] && echo "maintainer.test: OK"
exit "$fail"

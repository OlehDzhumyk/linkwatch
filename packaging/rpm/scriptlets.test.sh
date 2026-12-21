#!/bin/sh
# Table test of the .rpm scriptlets with the arguments that rpm gives them. The rules of the
# shared script bodies are in packaging/deb/maintainer.test.sh; this test is about the argument:
# only a first install makes the token; an upgrade or a reinstall keeps token, config and data;
# a removal stops the service and keeps token, config and data.
#   sh packaging/rpm/scriptlets.test.sh <folder with post, preun, postun>
# System commands are stubs; files are below a temporary root (LINKWATCH_TEST_ROOT). preun
# acts only on a host with systemd, so its argument is read through a stub systemctl there.
set -eu
dir=${1:?folder with the scriptlets post, preun, postun}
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

if [ -d /run/systemd/system ]; then
  : > "$work/systemctl.log"; run preun 1
  ! grep -q '^stop' "$work/systemctl.log" || bad "upgrade (preun 1) stopped the service"
  run preun 0
  grep -qx 'stop linkwatch.service' "$work/systemctl.log" || bad "removal (preun 0) did not stop the service"
fi

[ "$fail" = 0 ] && echo "scriptlets.test: OK"
exit "$fail"

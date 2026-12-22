# First lines of %pre; packaging/deb/preinst follows. rpm $1 = 1 is an install with no other version
# installed. A removal renamed an edited config to .rpmsave. Note it now: after the unpack, post.sh
# cannot tell the packaged default from a config that the user put there by hand before the install,
# and that one must stay.
root=${LINKWATCH_TEST_ROOT:-}
conf=$root/etc/linkwatch/linkwatch.toml
rm -f "$root/etc/linkwatch/.restore-config"
if [ "$1" = 1 ] && [ -f "$conf.rpmsave" ] && [ ! -e "$conf" ]; then
  : > "$root/etc/linkwatch/.restore-config"
fi
# dpkg keeps a deleted config file deleted; rpm writes it again at an upgrade. The admin deletes the
# sysctl file to undo its values (docs/INSTALL.md), so note that it is gone; post.sh deletes it again.
rm -f "$root/etc/linkwatch/.no-sysctl"
if [ "$1" -ge 2 ] && [ ! -e "$root/etc/sysctl.d/90-linkwatch.conf" ] && [ -d "$root/etc/linkwatch" ]; then
  : > "$root/etc/linkwatch/.no-sysctl"
fi
# A note of an install whose %post did not run: without this, an upgrade enables a disabled service.
# (dpkg needs the note in preinst `upgrade`; rpm runs %pre 1 again at a second try.)
rm -f "$root/etc/linkwatch/.new-install"
if [ "$1" = 1 ]; then set -- install; else set -- upgrade; fi

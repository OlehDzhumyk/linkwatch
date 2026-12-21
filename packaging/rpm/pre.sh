# %pre. rpm $1 = 1 is an install with no other version installed. A removal renamed an edited
# config to .rpmsave. Note it now: after the unpack, post.sh cannot tell the packaged default from
# a config that the user put there by hand before the install, and that one must stay.
root=${LINKWATCH_TEST_ROOT:-}
conf=$root/etc/linkwatch/linkwatch.toml
rm -f "$root/etc/linkwatch/.restore-config"
if [ "$1" = 1 ] && [ -f "$conf.rpmsave" ] && [ ! -e "$conf" ]; then
  : > "$root/etc/linkwatch/.restore-config"
fi

# First lines of %post; packaging/deb/postinst follows. rpm $1: 1 = first install, 2 or more =
# upgrade or reinstall. After a removal, the saved config comes back (as dpkg does): the default
# config beside a kept web token would open the UI to the network. This install then counts as
# an upgrade, so it makes no token.
root=${LINKWATCH_TEST_ROOT:-}
conf=$root/etc/linkwatch/linkwatch.toml
if [ -e "$root/etc/linkwatch/.no-sysctl" ]; then
  rm -f "$root/etc/sysctl.d/90-linkwatch.conf" "$root/etc/linkwatch/.no-sysctl"
fi
if [ -e "$root/etc/linkwatch/.restore-config" ]; then
  mv -f "$conf" "$conf.rpmnew"
  mv -f "$conf.rpmsave" "$conf"
  rm -f "$root/etc/linkwatch/.restore-config"
  echo "linkwatch: your configuration is back from linkwatch.toml.rpmsave"
  set -- configure upgrade
elif [ "$1" -ge 2 ]; then
  set -- configure upgrade
else
  set -- configure ""
fi

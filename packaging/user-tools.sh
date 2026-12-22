#!/bin/sh
# Shared by the three table tests of the install scripts (packaging/deb/maintainer.test.sh,
# packaging/rpm/scriptlets.test.sh, packaging/install-script.test.sh). Task 0534, owner decision
# 2026-12-22: only the admin adds the user linkwatch to the group netdev (docs/INSTALL.md, "The group
# netdev"), because a member can become root on some systems.
#   . packaging/user-tools.sh

# Stubs of each tool that changes a user or a group. Each logs its name and arguments, so a test can
# compare the calls with the exact ones that it wants. adduser fails while `<log>.no-adduser` exists.
user_tools() { # folder of the stubs, log
  for c in adduser useradd deluser userdel usermod groupadd addgroup groupmod groupdel gpasswd; do
    printf '#!/bin/sh\necho "%s $*" >> "%s"\n' "$c" "$2" > "$1/$c"
    chmod +x "$1/$c"
  done
  echo "[ ! -e \"$2.no-adduser\" ]" >> "$1/adduser"
  : > "$2"
}

# Prints each line of a unit that names netdev, but no comment.
unit_netdev() { # unit file
  grep -v '^[[:space:]]*[#;]' "$1" | grep netdev || true
}

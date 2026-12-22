---
id: 0526
title: "Package scripts: true remove message, next steps after a reinstall, a line when sysctl fails"
status: done
priority: p3
size: xs
depends:
branch: t3/task-0526
---

## Why

Journey audit J1 (task 0517, gap G10). Run of the 1.0.0 .deb on 2026-12-13:
- `dpkg -r` printed "ARP/rp_filter sysctl values stay active until reboot (file removed with
  the package)", but `/etc/sysctl.d/90-linkwatch.conf` stayed (it is a conffile; only `dpkg -P`
  removes it).
- `dpkg -r`, then `dpkg -i` again: `postinst` got the old version in `$2`, so it ran the
  upgrade branch. It printed no next step and left the service stopped (enabled, inactive).
- In a container, `sysctl -p /etc/sysctl.d/90-linkwatch.conf` failed on every key ("permission
  denied"); `postinst` hides it (`>/dev/null 2>&1 || true`) and prints nothing. The first
  `check` then fails on `icmp permission` with no hint from the install.
Kind: behaviour (package scripts). Model: Sonnet.

## Done when

- [x] `postrm remove` says that the sysctl file stays until purge; `postrm purge` says that it
      is removed and the values stay until reboot.
- [x] `postinst configure` prints the next-step lines also when the service is not active
      after the configure step (a reinstall after `dpkg -r`), not only when `$2` is empty.
- [x] A failed `sysctl -p` prints one line: "linkwatch: could not apply the sysctl file; run
      sudo sysctl -p /etc/sysctl.d/90-linkwatch.conf, see docs/INSTALL.md".
- [x] `packaging/deb/maintainer.test.sh` gets one row per item; each row fails on master.
- [x] CHANGELOG `Unreleased`.

## How to check

`sh packaging/deb/maintainer.test.sh` on the CI host. Revert one script change: its row fails.

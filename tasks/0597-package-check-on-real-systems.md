---
id: 0597
title: "Before the next release: install, reinstall and purge the .deb and .rpm on real systems"
status: done
priority: p2
size: s
depends: 0526
branch: t3/task-0597
---

## Why

Tasks 0526 and 0574 changed the package scripts and added a menu entry. Their tests use stubs. Nobody ran a real `dpkg` or `rpm`, built the .rpm with this change, or clicked the menu entry.

## Done when

- [x] `sh packaging/publish-release.test.sh` runs with the rpm tools and prints no "rpm rows skipped".
- [x] On a clean Debian system: install, upgrade of a running service, `dpkg -r`, install again, `dpkg -P`. The printed lines are true at each step.
- [x] The same on a system with rpm: install, upgrade, removal.

## How to check

The output of each step is in this file, without private data. A container with systemd is enough. The menu entry on a desktop needs a person: it is a box of task 0601.

## Result (2026-12-22)

Systems: `debian:bookworm` (systemd 252) and `fedora:latest` (Fedora 45, systemd 262, rpm with signature check), aarch64, systemd as PID 1, privileged containers. One static musl binary of 1.1.1, built once. Packages 1.1.1 and 1.1.2: the second has the same binary and one more comment line in the default config, so that dpkg and rpm see a new default. The configuration was edited (`[[interfaces]]` with the interface of the container), so the service recorded real ticks.

Package tests: `sh packaging/publish-release.test.sh` with rpmbuild, rpm, rpm2cpio and cpio prints `8 rows OK`, `build-deb 2 rows OK (dpkg-deb -f)`, `check-deb 3 menu rows OK`, `rpm 5 rows OK`, exit 0, and no "rows skipped".

After each step these were read: `systemctl is-active`, `is-enabled`, the process id, the listener on port 8080, `id linkwatch`, owner and mode of the files, checksums of the config and the token file, the number of sessions.

| Step | Printed | Read from the system (both systems, if not named) |
|---|---|---|
| First install | `installed and enabled, not started`, the check and the start command | inactive, enabled, user made, no listener, token and config 0640 `root:linkwatch`, data dir 0750 `linkwatch:linkwatch` |
| Start | - | active, listener on 0.0.0.0:8080, samples each second |
| Upgrade while it records | nothing from linkwatch | active, new process, same session with a gap of about 0.05 s, config and token not changed, new default as `.dpkg-dist` or `.rpmnew` |
| Same version again | rpm -U: "already installed", exit 2; `dnf reinstall` and `dpkg -i`: nothing | active, new process, nothing else changed |
| Older version over a newer one | dpkg: "downgrading" | as an upgrade |
| Disabled and stopped, upgrade | `the service does not run (it is disabled)` | inactive, disabled (before: enabled) |
| Disabled but runs, upgrade | nothing | active, new process, disabled (before: enabled) |
| Enabled but stopped, upgrade | `the service does not run` | inactive, enabled |
| Masked and stopped, upgrade | `(it is masked)`, `unmask` and `enable --now` | masked; the printed commands start it (before: the printed `start` failed) |
| Masked while it runs, upgrade | `masked, so it did not restart: the old version still runs` | same process id (before: no line) |
| `dpkg -r` | sysctl file `stays and applies at each boot until purge` | service and unit gone, no listener, sysctl file, config, token, data and user kept |
| `rpm -e`, `dnf remove` | sysctl file `is removed; its values stay active until reboot` | sysctl file gone (edited: `.rpmsave`), config `.rpmsave`, token, data and user kept |
| Install again | `the service does not run`, the steps; rpm also `your configuration is back` | inactive, enabled, same config, token and session; it starts |
| Debian: removal, install stops at the config question (exit 1), second try | the steps | enabled, config kept |
| `dpkg -P` while it runs, and after `dpkg -r` | sysctl file `is removed` | config, token, `/etc/linkwatch`, user and group gone; data kept |
| `dpkg -P` with `site.toml` in `/etc/linkwatch` | dpkg: directory not empty | `site.toml` kept |
| Full removal of the .rpm as documented | - | only the data and an edited sysctl file (`.rpmsave`) stay |
| Install over old data | as a first install | the service starts and opens the data |
| Group `linkwatch` exists | as a first install | user in that group (before, Fedora: `useradd` failed, no user, no token) |
| Sysctl file deleted, upgrade | nothing about it | stays deleted (before, Fedora: it came back) |
| Masked before the first install (Debian) | `installed and masked, not started` | masked (before: `installed and enabled`) |
| Upgrade from a package without this change | `(it is disabled)` | disabled |
| Restart of the container | - | an enabled service runs, a disabled one does not |
| Containers without systemd and `sysctl`: install, upgrade, remove, install, and purge on Debian | `could not apply the sysctl file` | each step exits 0 |

Faults found and corrected, each with a test row: the upgrade enabled a disabled service; false lines for a masked service; the `.rpm` brought a deleted sysctl file back; no user when the group existed (also `deploy/install.sh`). Lines of `docs/INSTALL.md` completed: purge deletes the user, a file of the user keeps `/etc/linkwatch`, `dpkg` asks about a changed default.

Known and documented, not changed: when a new system user got the number of the purged user, that user owns the old data, and `check` says `data dir` FAIL until the first start. systemd then gives the folder back.

A container does not show: Wi-Fi, NetworkManager, SELinux in enforcing mode, firewalld, mDNS, a real boot that applies `/etc/sysctl.d`, and the limits of the host kernel (`ping_group_range` was already open there, so no step shows that the sysctl file opens it). Only aarch64 was tested. The menu entry is in task 0601.

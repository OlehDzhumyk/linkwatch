---
id: 0597
title: "Before the next release: install, reinstall and purge the .deb and .rpm on real systems"
status: todo
priority: p2
size: s
depends: 0526
branch:
---

## Why

Tasks 0526 and 0574 changed the package scripts and added a menu entry. Their tests use stubs. Nobody ran a real `dpkg` or `rpm`, built the .rpm with this change, or clicked the menu entry.

## Done when

- [ ] `sh packaging/publish-release.test.sh` runs with the rpm tools and prints no "rpm rows skipped".
- [ ] On a clean Debian system: install, upgrade of a running service, `dpkg -r`, install again, `dpkg -P`. The printed lines are true at each step.
- [ ] The same on a system with rpm: install, upgrade, removal.
- [ ] The menu entry opens the UI on one desktop.

## How to check

The output of each step is in this file, without private data. A container with systemd is enough for the first three; the desktop needs a person.

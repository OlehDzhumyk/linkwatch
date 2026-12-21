---
id: 0574
title: App menu entry that opens the UI on the host
status: todo
priority: p3
size: xs
depends: 0567
branch:
---

## Why

Item 2 of the mockup notes: a start without a terminal. Without a system password dialog. Spec: §8 item 2.

## Done when

- [ ] The package installs a menu entry that opens `http://127.0.0.1:8080/`. It needs no rights and holds no secret.
- [ ] The package gets no new dependency. A host without a desktop installs as before. `check-deb.sh` checks the file.
- [ ] INSTALL says that another `[web] listen` port needs an own bookmark.

## How to check

Rejects: the entry runs a command with sudo or puts a code in a process argument.

`packaging/check-deb.sh` in CI. By hand on one desktop.

Model: Sonnet.

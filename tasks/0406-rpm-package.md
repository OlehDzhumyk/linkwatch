---
id: 0406
title: .rpm package next to .deb and .tar.gz (instead of Flatpak)
status: done
priority: p3
size: s
depends:
branch: t3/task-0406
---

## Why

Owner 2026-12-08: no Flatpak (a sandboxed user app cannot run a system service with CAP_NET_RAW, netlink and SO_BINDTODEVICE). Add an .rpm built from the same static binary, with the same systemd unit and sysctl file.

## Done when

- [x] INSTALL.md has the rpm steps.

Not done here, moved to 0582: CI builds and checks linkwatch_<ver>.x86_64.rpm and the aarch64 rpm;
the release publishes them with SHA256SUMS. Both need owner-only files.

Owned files: `packaging/**`, `docs/INSTALL.md`, `CHANGELOG.md`, this file.

## How to check

Full CI; for 0407-0411 also a run on the real platform.


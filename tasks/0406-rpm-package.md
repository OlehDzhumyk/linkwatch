---
id: 0406
title: .rpm package next to .deb and .tar.gz (instead of Flatpak)
status: done
priority: p3
size: s
depends:
branch:
---

## Why

Owner 2026-12-08: no Flatpak (a sandboxed user app cannot run a system service with CAP_NET_RAW, netlink and SO_BINDTODEVICE). Add an .rpm built from the same static binary, with the same systemd unit and sysctl file.

## Done when

- [x] The `.rpm` build script for x86_64 and aarch64 is in the repository.
- [x] INSTALL.md has the rpm steps.

Moved to 0582: CI checks the `.rpm` files and the release publishes them.

## How to check

Full CI; for 0407-0411 also a run on the real platform.


---
id: 0406
title: .rpm package next to .deb and .tar.gz (instead of Flatpak)
status: blocked
priority: p3
size: s
depends:
branch: t3/task-0406
---

## Why

Owner 2026-12-08: no Flatpak (a sandboxed user app cannot run a system service with CAP_NET_RAW, netlink and SO_BINDTODEVICE). Add an .rpm built from the same static binary, with the same systemd unit and sysctl file.

## Done when

- [ ] CI builds and checks linkwatch_<ver>.x86_64.rpm and aarch64 rpm; release publishes them with SHA256SUMS.
- [x] INSTALL.md has the rpm steps.
- [ ] Owned files: 

## Blocked

Scripts, tests and INSTALL.md are done. The first box needs edits in owner-only files (`.github/workflows/ci.yml`, `release.yml`, `ci/Containerfile`): owner-only diff, not applied (owner away). Until then no CI job builds the .rpm and no release publishes it.

## How to check

Full CI; for 0407-0411 also a run on the real platform.


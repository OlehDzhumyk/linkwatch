---
id: 0485
title: "After 1.0: one ARMv6 build check (Raspberry Pi Zero W)"
status: blocked
priority: p3
size: s
depends: 0133
branch:
---

## Why

Blocked, 2026-12-25: it waits for a Raspberry Pi or the yes of the owner.

A tester has a Raspberry Pi Zero W (ARMv6, 32-bit OS only, 512 MB RAM, Wi-Fi 2.4 GHz only, no
Ethernet). Releases are amd64 and arm64 only, and Debian `armhf` is ARMv7. Goal: one check that
a hand build for this board works, so we can build a package for the tester on request. Not a
supported target, no CI job, no release file. Kind: tooling. Model: Sonnet.

## Done when

- [ ] `cargo build --release --target arm-unknown-linux-musleabihf` (default features) passes in the CI image; any fix stays small and portable (no ARMv6-only code).
- [ ] `packaging/build-deb.sh` makes an `armhf` package from that binary; `linkwatch --version` runs on ARMv6 (qemu-arm user mode or the real board).
- [ ] `docs/INSTALL.md` "build it yourself" gets the target name and one line: ARMv6 is a hand build, not tested in CI; Wi-Fi only, so no Wi-Fi/Ethernet compare without a USB Ethernet adapter.

## How to check

The build command above in the CI image; `qemu-arm` runs `linkwatch --version`; `ak check fast`.

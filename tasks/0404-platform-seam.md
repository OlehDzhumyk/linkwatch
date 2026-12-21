---
id: 0404
title: After 1.0: platform seam: lw-sense behind traits, macOS and Windows compile check in CI
status: blocked
priority: p3
size: m
depends:
branch:
---

## Why

Owner 2026-12-08: macOS and Windows hosts as second and third observation points for `compare`, after 1.0. Estimate and limits: HANDOFF owner-answers line of 2026-12-08. Today `lw-sense` (~4200 lines) and `lw-check` (~1300 lines) read netlink, nl80211, /proc, /sys and use SO_BINDTODEVICE. Put each source (link, wifi, host, counters, clock, lan, probes) behind a trait; Linux stays the only implementation. CI builds the portable crates for `aarch64-apple-darwin` and `x86_64-pc-windows-msvc`. Kind: refactor (no golden change).

Prerequisite found by audit 2026-12 (task 0543, blocked): cut the `lw-store` to `lw-sense` edge (clock functions and the chrony check) as part of the seam; see the Blocked section of `tasks/0543-store-without-sense-audit-2026-12.md`.

## Done when

- [ ] Every Linux-only call is inside a Linux module of lw-sense or lw-check; the other crates build for macOS and Windows in CI.
- [ ] No golden change; Linux behaviour unchanged.
- [ ] Owned files: 

## How to check

Full CI; for 0407-0411 also a run on the real platform.


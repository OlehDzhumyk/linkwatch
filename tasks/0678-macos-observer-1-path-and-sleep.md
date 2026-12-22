---
id: 0678
title: "macOS observer, part 1: link, probes, sleep (M1, M2, M3)"
status: todo
priority: p1
size: m
depends: 0612, 0632
branch:
---

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 1 of task 0407. Plan: `docs/design/platform-maximum.md`, section 4.5. D1 a: a LaunchDaemon, no location permission. D2 a: the router MAC is missing.

## Done when

- [ ] `linkwatch run` records a session on a Mac with M1, M2 and M3; the refusal of task 0590 goes for macOS.
- [ ] The session loads in `analyze` and `compare` on Linux; the signal set marks each value that the Mac does not give.
- [ ] The notes and boxes of task 0407 about tests, `host_name`, `is_root` and IPv6 prefixes in alerts are done.
- [ ] V72: multicast, drops, collisions and MTU of `if_data64`. V82: EEE and flow control flags of `SIOCGIFMEDIA` (docs/design/collection-inventory.md).

## How to check

A session of 10 minutes on the development Mac, in `testdata/golden/local-*` only; full CI.

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`

---
id: 0681
title: "Windows observer, part 2: Wi-Fi, host, addresses, adapter (W2, W6 to W10)"
status: blocked
priority: p3
size: m
depends: 0680
branch:
---

Waits (owner 2026-12-22): Windows maybe later, not now.

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 2 of task 0408. W8 and W10 run on a GitHub runner. W2, W6, W7 and W9 need a Windows computer with Wi-Fi: until then a session marks them "not proved".

## Done when

- [ ] W8 and W10 are in the session and ran on a runner.
- [ ] W2, W6, W7 and W9 are written from the documentation. A retry counter that is always 0 is "missing", not "no retries".
- [ ] Tests WT1 to WT4 are listed for the owner.
- [ ] From 0408: a session recorded on Windows loads in `compare` on Linux.

## How to check

The GitHub run; full CI; a real computer when the owner has one.

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`

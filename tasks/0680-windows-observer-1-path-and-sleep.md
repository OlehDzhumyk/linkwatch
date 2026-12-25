---
id: 0680
title: "Windows observer, part 1: link, probes, sleep, TCP values (W1, W3, W4, W5)"
status: blocked
priority: p3
size: m
depends: 0612, 0632, 0757
branch:
---

Waits (owner 2026-12-22): Windows maybe later, not now.

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 1 of task 0408. Plan: section 5.3. D4 a: a normal service, no administrator in operation, no location. No Windows computer exists here: a GitHub Windows runner can run these four without Wi-Fi.

## Done when

- [ ] `linkwatch run` records a session on a GitHub Windows runner with W1, W3, W4 and W5; the refusal of task 0590 goes for Windows.
- [ ] The session loads in `analyze` on Linux; the signal set marks each value that is missing.
- [ ] From 0408: the own IPv6 prefixes reach the alert redaction before the first push; the token file has access protection, or there is no web token; the boot clock is real before the sync check can be true (`docs/design/platform-seam.md`, section 9).
- [ ] From 0407: Clippy `-D warnings` passes on Windows.
- [ ] From 0824: on Windows `boot_ns` and `Instant` both count the sleep, so a sleep in a router poll is seen only over 20 s. Add a clock that stops in a sleep (`QueryUnbiasedInterruptTime`).
- [ ] From 0853: the place of the service file on Windows is decided before a Windows release.
- [ ] The TCP and DNS probes over IPv6 (`tcp6`, `dns6`, `dns6_class`) run too, or the signal set marks them as missing.

## How to check

The GitHub run; full CI. The text says "not tested on a real computer".

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`

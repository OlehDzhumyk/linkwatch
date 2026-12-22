---
id: 0680
title: "Windows observer, part 1: link, probes, sleep, TCP values (W1, W3, W4, W5)"
status: blocked
priority: p3
size: m
depends: 0612, 0632
branch:
---

Waits (owner 2026-12-22): Windows maybe later, not now.

## Why

Owner 2026-12-22: "треба збирати всі дані які можем на кожній платформі". Part 1 of task 0408. Plan: section 5.3. D4 a: a normal service, no administrator in operation, no location. No Windows computer exists here: a GitHub Windows runner can run these four without Wi-Fi.

## Done when

- [ ] `linkwatch run` records a session on a GitHub Windows runner with W1, W3, W4 and W5; the refusal of task 0590 goes for Windows.
- [ ] The session loads in `analyze` on Linux; the signal set marks each value that is missing.
- [ ] The boxes of task 0408 about the token file, the boot clock and IPv6 prefixes are done.

## How to check

The GitHub run; full CI. The text says "not tested on a real computer".

Files you own: `crates/lw-sense/**`, `crates/lw-run/src/**`, `crates/lw-check/src/**`, `Cargo.toml`, `Cargo.lock`, `docs/design/platform-maximum.md`, `CHANGELOG.md`

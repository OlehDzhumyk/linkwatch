---
id: 0134
title: P2: Dependabot netlink-sys 0.9 (needs a real-host test)
status: blocked
priority: p3
size: s
depends: 
branch: 
---

## Why

Blocked, 2026-12-25: it waits for a real host for the test.

A netlink change cannot be tested on the Mac or in Docker alone.

## Done when

- [ ] The update builds and passes CI.
- [ ] The owner runs a real-host test of the link code.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Then a real-host test, when the owner asks.

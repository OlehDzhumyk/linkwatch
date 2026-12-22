---
id: 0135
title: P3: owner reviews the public real fixture
status: dropped
priority: p2
size: xs
depends: 
branch: 
---

## Why

The fixture is public. Only the owner can say it has no private data.

## Decision

Owner, 2026-12-22: closed. All public fixtures are synthetic, and git history has no real one. No real session is made public;
real nights are checked only on the owner's computer.

## Done when

- [ ] The owner reviews the fixture for private data.
- [ ] The owner approves it or asks for a change.

## How to check

`tools/privacy-check.sh` is clean; the owner reads the fixture.

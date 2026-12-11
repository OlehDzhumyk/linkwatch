---
id: 0090
title: F1: one headline rule in the web, live line cap, no data loss
status: done
priority: p0
size: m
depends: 
branch: t3/web-live-headline-data-loss
---

## Why

The web had its own headline rule, the live report could drop data, and a lock could block.

## Done when

- [x] One headline rule in the web (`verdict::headline`).
- [x] Live line cap; older-day re-read; support-pack memory; no blocking lock.
- [x] Merged into master (76cb64e).

## How to check

Merged. See the CHANGELOG and `git log` for 76cb64e.

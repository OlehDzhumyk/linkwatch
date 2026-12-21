---
id: 0558
title: Measure more when the channel becomes busy
status: done
priority: p1
size: m
depends: 0557
branch: t3/task-0558
---

## Why

Owner 2026-12-21. A scan runs every 15 minutes and the channel load is read every 10 s. A short busy episode gets one or two scans.

## Done when

- [x] When the channel stays busy above a named limit, one scan starts at once, and the channel load is read every 1 s until the channel is calm.
- [x] The extra scans have a named rate limit. Ticks during such a scan are marked and are no evidence (ADR 0010).
- [x] The record says why the extra scan ran.

## How to check

A state test with a busy sequence: start, rate limit, return to calm. Model: Opus (the scan disturbs the measurement).

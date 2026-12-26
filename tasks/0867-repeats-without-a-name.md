---
id: 0867
title: "The report shows outages that look the same and have no name"
status: todo
priority: p3
size: m
depends: 0865, 0637
branch:
---

## Why

Owner 2026-12-26 ([docs/design/analysis-concept.md](../docs/design/analysis-concept.md), section 4.7 and step S8).

## Done when

- [ ] Only from 3 incidents on 3 different days: one sentence with counts ("in 6 of 7 outages; in 2 of 70 other times"), at most 3 signals.
- [ ] The sentence says "at the same time" and never names a cause. It changes no verdict.
- [ ] It is never in a pack for a provider (test).
- [ ] "Not observed" never counts as equal or as different (test).

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

Files you own: named in the brief

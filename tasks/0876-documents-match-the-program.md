---
id: 0876
title: "The documents say what the program does today"
status: done
priority: p2
size: m
depends:
branch: t3/sonnet-docs-fixes-user-group
---

## Why

The owner asked on 2026-12-26 for a check of all documents in stages. Four read-only checks found 100 false or missing statements (2 must).

## Done when

- [x] Each finding is corrected, in four branches `t3/sonnet-docs-fixes-*` (user, reference, design A, design B).
- [x] Another agent checked each changed sentence against the code.

## How to check

Documents only. The two musts need code: 0860 (`daily_max_age_days`) and 0875 (names of the site plan in a strict pack).

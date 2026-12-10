---
id: 0479
title: "linkwatch check speaks Ukrainian too (a language choice for every check item)"
status: todo
priority: p2
size: s
depends: 0473
branch:
---

## Why

Batch 1 (task 0473) added a check line for skipped tethering links in English only. No `linkwatch check` item has a UK text today and `check` has no language choice, while the web UI and the support pack are EN and UK (AGENTS.md "Hit every surface": strings).

## Done when

- [ ] `linkwatch check` picks the language like the other CLI surfaces (flag or locale; the same rule as the support pack), default English.
- [ ] Every check item, including the 0473 tethering line, has a natural UK text (never Russian); one test per item pair.
- [ ] CHANGELOG line.

## How to check

Full CI on the CI host.

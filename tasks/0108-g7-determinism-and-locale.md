---
id: 0108
title: G7: determinism tests, proptest, locale-code coverage, no Russian letters in UK strings
status: doing
priority: p1
size: m
depends: 
branch: t3/determinism-locale-gates
---

## Why

Results must not depend on time zone or locale. Every message and verdict code needs English and Ukrainian text. Ukrainian text must never contain Russian-only letters.

## Done when

- [ ] Golden tests also run under `TZ=Pacific/Chatham` and a non-C locale.
- [ ] The first proptest invariants exist for the core.
- [ ] A check fails when a `msg!` code or verdict code has no EN or UK key.
- [ ] A check rejects `ы`, `э`, `ъ`, `ё` in `locale_uk.ts`.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Remove one UK key in a scratch branch; the coverage check fails.

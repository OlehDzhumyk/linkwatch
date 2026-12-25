---
id: 0623
title: "Headline of mixed: the words are not exact when both paths fail at the same layer"
status: dropped
priority: p3
size: s
depends: 0127
branch:
---

## Why

Wi-Fi and a cable fail at the same layer beside a healthy third path. The verdict is `mixed` (ADR 0023). The headline says "Paths failed at different points at the same time". That is not exact here.

## Done when

- [ ] The headline is true for both cases of `mixed`, in each language, and it blames no layer.
- [ ] The verdict does not change. Each golden diff is explained.

## How to check

A row in the test table of `verdict::headline` for each case; the checks of AGENTS.md "Verifying".

## Dropped

2026-12-25: moved to 0655

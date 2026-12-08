---
id: 0400
title: Compare and pack agree when a polluted point fails with its own cable up
status: in-progress
priority: p3
size: s
depends: 0399
branch: t3/w20-0400
---

## Why

Review 0399 r1 (nits):
- f1 (CONFIRMED): clean A Wi-Fi fails, polluted B Wi-Fi fails with its own cable up, nobody else ->
  kind `partial_overlap` with detail "2 of 2 active observers failed" (`compare/kind.rs:77`): the kind
  says "partial", the text says "all".
- f2 (PLAUSIBLE): same input -> the support pack still sets `wifi_only_fault` from B's own Wi-Fi problem
  and B's own cable (`pack_rules/faults.rs:52`), while compare says `partial_overlap`. On base both said
  Wi-Fi only. Two surfaces disagree.
- f3: doc line at `compare/one_path.rs:44` is 161 chars (limit 140).
Kind: behaviour fix (surface agreement). Model: Sonnet.

## Done when

- [ ] Compare and support pack give the same answer for the f1 input (decide which; say why in Result).
- [ ] The detail text matches the kind.
- [ ] The doc line is wrapped.

## How to check

`ak check fast`; full CI.

## State table

All points are on one network. A is Wi-Fi only. B has a cable and Wi-Fi; its Wi-Fi episode is
`wifi_problem` (its own cable stayed up). C is a second Wi-Fi only point.

| Case | Compare kind | Detail | Pack `wifi_only_fault` |
|---|---|---|---|
| clean A fails alone, clean B up | `local_only` | only A failed, 1 other stayed online | true (as on base) |
| clean A and polluted B fail (f1) | `partial_overlap` | only a polluted observer's wired path stayed online, no count | false (base: true) |
| clean A and clean B fail | `wifi_only_outage` | all 2 active Wi-Fi observers failed | true (as on base) |
| only polluted B fails, clean A up | `not_confirmed` | only polluted observer(s) failed | false (base: true) |
| clean A and polluted B fail, clean C up | `partial_overlap` | 2 of 3 active observers failed | false (base: true) |

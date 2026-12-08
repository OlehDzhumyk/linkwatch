---
id: 0400
title: Compare and pack agree when a polluted point fails with its own cable up
status: doing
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

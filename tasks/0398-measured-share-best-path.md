---
id: 0398
title: Measured share uses the best single path (owner 2026-12-08)
status: todo
priority: p2
size: s
depends: 0390
branch:
---

## Why

Review 0390 r1 f1; owner decision 2026-12-08: the `little_measured` share (MIN_MEASURED_SHARE, 5 %)
is the share of the best single configured path, not the sum over all paths. A good cable must not
hide a Wi-Fi path that measured nothing, and a dead extra path must not pull a good path down.
Kind: behaviour change (headline). Model: Sonnet.

## Done when

- [ ] `little_measured` uses max over configured paths of measured / (measured + no-link) ticks.
- [ ] Rows: one path at 50 % and one at 0 % -> not `little_measured`; both at 3 % -> `little_measured`;
      red on base where the result changes.
- [ ] Golden diff explained per entry, or none.

## How to check

`ak check fast`; full CI; local golden check.

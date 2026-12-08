---
id: 0314
title: "1.0 R5: an ADR fixes the shape of IPv6 data as additive"
status: done
priority: p2
size: xs
depends:
branch: t3/w19-0314
---

## Why

docs/RELEASE-1.0.md R5 and owner decision O2 (changed to b on 2026-12-06): IPv6 is probed in
1.0 (task 0228, after 0235, 0224, 0226). The ADR fixes the data shape that 0228 implements, so
the 1.0 session format stays additive.

## Done when

- [x] `docs/adr/0012-ipv6-is-additive.md`: IPv6 results come as new optional fields of a sample
      (for example `gw6`, `net6`) and new path states only behind a format version step; an old
      reader ignores them; the verdict rules for IPv4 do not change.

## How to check

Read the ADR against docs/CONTRACTS.md (session format rule of 0308).

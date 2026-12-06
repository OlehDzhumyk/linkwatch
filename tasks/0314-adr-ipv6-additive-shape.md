---
id: 0314
title: "1.0 R5: an ADR fixes the shape of IPv6 data as additive"
status: todo
priority: p2
size: xs
depends:
branch:
---

## Why

docs/RELEASE-1.0.md R5 and owner decision O2 (default accepted 2026-12-06): IPv6 is not probed
in 1.0. The 1.0 session format must not block it later.

## Done when

- [ ] `docs/adr/00NN-ipv6-is-additive.md`: IPv6 results come as new optional fields of a sample
      (for example `gw6`, `net6`) and new path states only behind a format version step; an old
      reader ignores them; the verdict rules for IPv4 do not change.

## How to check

Read the ADR against docs/CONTRACTS.md (session format rule of 0308).

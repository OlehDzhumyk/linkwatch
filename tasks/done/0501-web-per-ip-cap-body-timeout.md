---
id: 0501
title: "Web: per-IP connection share and a request body timeout"
status: done
priority: p1
size: s
depends: 0499
branch: t3/web-per-ip-share-body-timeout
---

## Why

Review 0499 r1 f1 (reviews/2026-12-10-0499-claude-opus-5-5.md): one LAN peer with no credential
can hold all 64 connection slots with slow request bodies (hyper http1 has no body read timeout),
so the owner gets no UI. The probes are safe. Not a regression, but the cheapest UI denial from one
address. f2: the listener stays open up to 5 s after the stop signal. Kind: security fix, small.
Model: Sonnet.

## Done when

- [x] `serve_capped` caps open connections per peer IP (named limit in crates/lw-web/src/limits.rs with a reason; one browser opens at most 6), released with the slot. Value 32, not 16: one address keeps every live stream and the 503 of the live limit.
- [x] Routes that read a body have a whole-request timeout (named limit), so a slow body frees its slot.
- [x] Test: 64 slow-body connections from 127.0.0.1 -> a client from 127.0.0.2 gets 200.
- [x] f2: the listener is dropped right after the accept loop ends.

## How to check

The test fails on master; `FULL=1 ak ci remote` GREEN.

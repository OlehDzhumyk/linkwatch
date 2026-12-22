---
id: 0534
title: Manager events (0426) follow-ups: bundle codes, real bus check, gap meaning, netdev group
status: blocked
priority: p3
size: s
depends: 0426
branch:
---

## Why

Reviews 0426 r1 and r2 (reviews/2026-12-13-0426-claude-opus-5-5-r1.md, -r2.md) left these open.

## Done when

- Moved to 0598: f4: the evidence bundle keeps the codes of a `manager` event (a manager arm in `crates/lw-store/src/evidence/redact.rs`); still no name, path or address. A test fails on master.
- [ ] owner: f2: one short manual run with NetworkManager on a real system bus (lab, owner yes for the run): a full signal queue does not delay method replies to the 2 s timeout; result in the task.
- Moved to 0600: f7: the analyzer task that first reads `manager` gaps states that a gap means "maybe lost" and can count a device outside the run.
- [ ] owner: f6 (owner decision): `SupplementaryGroups=netdev` in the systemd unit, so wpa_supplicant and iwd are readable; without it they stay `not_seen permission`.

## How to check

Full CI on the CI host.

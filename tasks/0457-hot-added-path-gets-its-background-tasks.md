---
id: 0457
title: A hot-added path gets target watch, Wi-Fi poll, rtnl, counters, lease and sentinels (review 0434 f1, f2)
status: todo
priority: p1
size: m
depends: 0434
branch:
---

## Why

Review 0434 r1 (reviews/2026-12-09-0434-claude-opus-5-5-r1.md) f1, f2. After 0434, a path added at run time is probed by the tick, but the start-time copies of the interface list do not know it: target watch (`crates/lw-run/src/target_watch.rs:45` returns None, so no `network_change` and no session split; targets and fingerprint in meta stay empty), Wi-Fi poll, scan and events (no station and power-save data, so no masking evidence for that path), rtnl, counters, lease, sentinels. In auto mode a new session can start days later. Kind: behaviour change (collector). Model: Opus. Choose one design and say why: (a) a hot add splits the session the way `network_change` does (new session starts all tasks with the full list), or (b) each task reads `IfaceList`. The split must not look like a restart with a gap to the analysis.

## Done when

- [ ] A test: zero paths at start, `eth1` appears, then `eth1` joins another network: a `network_change` (or the split of design a) is written and meta has targets and fingerprint.
- [ ] A test: a hot-added Wi-Fi path gets station and power-save samples within one poll period.
- [ ] Review 0434 f3 (headline share counts hours with zero paths as not seen) is written as a Follow-up only (analyzer frozen).
- [ ] No new Verdict, cause or Attribution; golden diff empty or each entry explained.

## How to check

Full CI on the CI host; local golden check (coordinator).

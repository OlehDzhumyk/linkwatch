---
id: 0487
title: "Release arch review 16 should items for 1.0: event text, lw-run lib.rs size, deep limits"
status: todo
priority: p2
size: s
depends: 0462
branch:
---

## Why

Release architecture review 16 (2026-12-10). Small items that a person sees or that block the
next change. Kind: cleanup. Model: Sonnet.

## Done when

- [ ] 8 event kinds show a word, not the raw code, in EN and UK (`src/web/ui/src/format.ts:351` default case): Uevent, NetworkChange, Retention, LogFact, Readiness, EvidenceLevel, PathTrace, Pmtu (or the server leaves a kind out of the list, with the reason in a comment). Task 0437 keeps `rtnl` and `dhcp_lease`.
- [ ] `crates/lw-run/src/lib.rs` well under 500 lines: `config_json`, `next_start`/`NextStart` and the interface resolution in their own files (pure move).
- [ ] `level_task.rs:18` `DEEP_BOOT_MAX_NS` is derived from `lw_config::evidence::limits::DEEP_MAX_HOURS`.
- [ ] `deep_disk_ok(None)` (`crates/lw-config/src/evidence.rs:167-169`): unknown free space keeps deep on; a `docs/LIMITS.md` row says so and why, or unknown ends deep (pick one, say which).

## How to check

`ak check fast`; UI `npm run check && npm run build`; full CI.

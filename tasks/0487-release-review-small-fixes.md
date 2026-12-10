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

- [ ] Quality review should 3: `GET /api/level` does not read the whole events stream (`level_task.rs:273` `last_level_event`, `api/level.rs:68`): keep the last `EvidenceLevel` event in kept facts (the `MarkCache` pattern) or in `LiveSnapshot`; a counting reader test shows one read.
- [ ] Quality review should 2 (decision, coordinator, owner may revert: show the undercount now, store seconds after 1.0): when a day has more than 50 outages (`outages_more`), stats (`lw-session/src/stats.rs:207`) mark `network_s` as a lower bound in API, Markdown and UI; storing the seconds per kind and canary is a daily-format change for after 1.0.

- [ ] 0462 follow-up: `examples/linkwatch.toml` has `internet6` and `tcp6` (commented defaults, ADR 0012).

## How to check

`ak check fast`; UI `npm run check && npm run build`; full CI.

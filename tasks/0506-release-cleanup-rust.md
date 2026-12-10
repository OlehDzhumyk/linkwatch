---
id: 0506
title: "Release cleanup C: store, security watch, web and retention follow-ups"
status: todo
priority: p1
size: m
depends: 0501
branch: t3/task-0506-cleanup-rust
---

## Why

Review follow-ups of the 2026-12-10 wave outside classify. Kind: small fixes and tests. Model: Sonnet.

## Done when

- [ ] 0497 r3 f1: `CLOSE_COMPRESS_WAIT` doc states the true stop budget (lw-store limits.rs:8).
- [ ] 0497 r3 f2: a test of the `claim_for_append` timeout path (gzip longer than the wait -> one DroppedRecords).
- [ ] 0497 r1 f3 (one extra heartbeat after a stall) and f4 (1-day step goes to D+1 file): fix or state in docs with a reason; negative `gap_s` guarded.
- [ ] 0498 r2 f1: the `Unknown` arm of target_watch.rs:106 also compares the subnet; gate row "no gateway both sides, another subnet -> false".
- [ ] 0498 r2 f2: a Wi-Fi target with no SSID uses the subnet rule alone.
- [ ] 0501 r1 f1: an IPv6 peer counts by its /64 (named in limits.rs); one row.
- [ ] 0494 r1 f1: a test that the sign-in paths answer the same for owner, guest and stale cookie.
- [ ] b11 r3: "while the clock is new" -> "newly synced" (Msg f_retention_age_waits_slow, locale keys, lw-check); kept.rs counts bundles by `RetentionDeletion.bundle`; events.ts counts bundle rows without the field.
- [ ] 0403: one Msg `cp_not_ranked` for Markdown, pack and web; `cmp.not_ranked` deleted. Tick the line in task 0403.

## How to check

A red test on base for each fix; `FULL=1 ak ci remote` GREEN; UI check and build if events.ts or locale changes.

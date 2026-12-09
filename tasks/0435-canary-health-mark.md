---
id: 0435
title: Canary health mark next to every answer (Now, alerts, statistics)
status: todo
priority: p1
size: m
depends: 0419, 0420, 0270
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3.0, gap G18. Owner 2026-12-08: the canary answer is trustworthy only because
the canary host is well configured. Every answer must show the canary's own health next to it.
Today the facts exist in three places: readiness (`crates/lw-check/src/readiness.rs`), Observer
Trust of a report (report only), and the live host-stall mark (`LiveVerdict::host_stalled`). No surface joins
them. Model: Sonnet. Kind: feature; no new verdict or cause.

## Done when

- [ ] One pure rule `crates/lw-core/src/verdict/canary_health.rs` with two inputs. Live (Now view, alerts): the readiness event at start is `GO` or `GO WITH CAVEATS`, the tick is not host-stalled (`host_stalled`), and no `HostAlert` event (a point event; it has no clear) falls from `HOST_NEAR_BEFORE_S` (30 s) before the tick to `HOST_NEAR_AFTER_S` (15 s) after it (the analyzer's near window, `crates/lw-core/src/analyze/windows.rs`; docs/design/canary-mark-and-stats.md §2 after 0451 merges). Report (report and statistics surfaces): the same plus Observer Trust is not `polluted`. The tick never computes Observer Trust.
- [ ] The run records the readiness level at start as an event, if it is not recorded today (additive).
- [ ] The Now view, the outage alert (0420) and the statistics view (0429) show the mark; when not healthy they say "canary not healthy" with the reason, EN and UK, and do not blame the network.
- [ ] Test that fails on master (live): a Wi-Fi outage alert while a `driver_reset` host alert is open, or with readiness `NO-GO` at start, says "canary not healthy" and blames no network; with readiness `GO` and no open host alert it gives the Wi-Fi answer with "canary healthy".
- [ ] Test that fails on master (report): a session with `polluted` Observer Trust gives "canary not healthy" in the report and statistics data; a clean session gives "canary healthy".
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-core/src/verdict/canary_health.rs, crates/lw-run/src/readiness_event.rs, crates/lw-run/src/tick/outage_alert.rs, crates/lw-web/src/**, src/web/ui/**, tasks/0435-*.md, crates/lw-run/src/lib.rs, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI; UI check and build; local golden check.

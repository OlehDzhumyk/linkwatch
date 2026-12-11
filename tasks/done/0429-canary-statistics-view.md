---
id: 0429
title: Statistics view of the canary question (day, week, month, longer) with an opt-in push digest
status: done
priority: p1
size: m
depends: 0326,0427,0435
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 6-7, gap G11. Owner 2026-12-08: a summary is wanted, but not in alerts.
A statistics view in the web UI per day, week, month and longer. Its centre is the canary question
(design 3.0): for each outage, where (device or Wi-Fi, router, internet, or the measuring host),
when, how long, and whether the canary was healthy. Around it: availability, blame, worst hours,
change against the previous period. An opt-in push digest is allowed, off by
default. Months need daily summaries that outlive day files (0326). Model: Sonnet. Kind: feature.

## Done when

- [x] The view reads the daily summaries of 0326 and shows day, week, month and the whole kept range; the numbers come from the existing report rules (no new rule, no new cause).
- [x] Each outage row shows where, start time, duration and the canary health mark of 0435; an outage in a period where the canary was not healthy is shown as "canary not healthy" and is not counted as network downtime.
- [x] Optional `[alerts] digest = "off" | "weekly" | "monthly"` (additive key, default `off`); the digest goes by ntfy only.
- [x] Test that fails on master: 70 synthetic daily summaries with their day files deleted give a month availability and the change against the previous month; with the default config no digest message is sent.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-session/src/stats.rs, crates/lw-run/src/digest_task.rs, crates/lw-web/src/**, src/web/ui/**, tasks/done/0429-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI; UI check and build.

---
id: 0429
title: Canary statistics view (day, week, month, longer) with an opt-in push digest
status: todo
priority: p1
size: m
depends: 0326,0427
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3 steps 6-7, gap G11. Owner 2026-12-08: a summary is wanted, but not in alerts.
A canary statistics view in the web UI per day, week, month and longer: availability, outages,
blame, worst hours, change against the previous period. An opt-in push digest is allowed, off by
default. Months need daily summaries that outlive day files (0326). Model: Sonnet. Kind: feature.

## Done when

- [ ] The view reads the daily summaries of 0326 and shows day, week, month and the whole kept range; the numbers come from the existing report rules (no new rule, no new cause).
- [ ] Optional `[alerts] digest = "off" | "weekly" | "monthly"` (additive key, default `off`); the digest goes by ntfy only.
- [ ] Test that fails on master: 70 synthetic daily summaries with their day files deleted give a month availability and the change against the previous month; with the default config no digest message is sent.
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Owned files: crates/lw-session/src/stats.rs, crates/lw-run/src/digest_task.rs, crates/lw-web/src/**, src/web/ui/**, tasks/0429-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/event.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**

## How to check

Full CI; UI check and build.

---
id: 0435
title: Canary health mark next to every answer (Now, alerts, statistics)
status: todo
priority: p1
size: m
depends: 0420, 0270
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), section 3.0, gap G18. Owner 2026-12-08: the canary answer is trustworthy only because
the canary host is well configured. Every answer must show the canary's own health next to it.
Today the facts exist in three places: readiness (`crates/lw-check/src/readiness.rs`), Observer
Trust of a report, and the live host-stall mark (`LiveVerdict::host_stalled`). No surface joins
them. Model: Sonnet. Kind: feature; no new verdict or cause.

## Done when

- [ ] One pure rule `crates/lw-core/src/verdict/canary_health.rs`: healthy when the readiness level is `GO` or `GO WITH CAVEATS`, Observer Trust is not `polluted`, and the live tick is not host-stalled; else not healthy with the reason.
- [ ] The run records the readiness level at start as an event, if it is not recorded today (additive).
- [ ] The Now view, the outage alert (0420) and the statistics view (0429) show the mark; when not healthy they say "canary not healthy" with the reason, EN and UK, and do not blame the network.
- [ ] Test that fails on master: a live Wi-Fi outage with a `polluted` Observer Trust gives "canary not healthy" in the Now headline data and in the alert text, and no network blame; the same outage with a clean observer gives the Wi-Fi answer with "canary healthy".
- [ ] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
- [ ] Owned files: crates/lw-core/src/verdict/canary_health.rs, crates/lw-run/src/readiness_event.rs, crates/lw-run/src/tick/outage_alert.rs, crates/lw-web/src/**, src/web/ui/**, tasks/0435-*.md, crates/lw-run/src/lib.rs, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/event.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**

## How to check

Full CI; UI check and build; local golden check.

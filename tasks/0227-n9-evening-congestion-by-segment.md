---
id: 0227
title: N9: evening congestion finding by segment (home, provider, internet), free of own load
status: todo
priority: p2
size: s
depends: 0129
branch:
---

## Why

Plan: [docs/DIAGNOSTICS-METHODS.md](../docs/DIAGNOSTICS-METHODS.md), layer "analysis methods".
Ids: FS = FAILURE-SCENARIOS, IA = INCIDENT-ATTRIBUTION §7 and §10, H = HOST-ISOLATION-SCENARIOS.
What exists: peak (18-24) and off-peak internet RTT p95 (`stages/iface_report.rs`), the drop
patterns `pt_hour` and `pt_evening`, the speed finding `f_evening_speed` (`analyze/detect.rs`), and
the session blinds M4, M6, M13. What is missing: a finding for loss-free evening RTT growth (FS A8:
"handled (report)", IA §9 row 11: partial) that says *where* it grows. The gateway RTT also grows in
the evening when the neighbours' Wi-Fi is busier, so the segment split is the value.

1. **Feasibility.** Possible; analysis only. Limits: needs at least 2 evenings and off-peak data;
   own load (M6, M13) and power save (M4) blind it; the ISP hop RTT exists only when the hop was
   found (else the split is home against internet only).
2. **How.**
   - Per path and per segment: gateway RTT (`hour_gw` exists), ISP hop RTT (add `hour_isp` in the
     RTT accumulator, in the form that task 0129 introduces), internet RTT (`hour_net`), loss per
     hour (`hour_loss`), channel busy per hour for Wi-Fi.
   - Rule (new `crates/lw-core/src/analyze/stages/congestion.rs`): evening = 18-24 local, quiet =
     02-07 local. A segment "rises" when its evening p95 ≥ max(`RISE_FACTOR` × quiet p95, quiet p95
     + `RISE_MIN_MS`). Element = the first segment that rises while the segment before it rises by
     less than `UPSTREAM_SHARE` of that growth: gateway → `wifi` (home), ISP hop → `isp`, internet
     only → `internet`. No finding when M4, M6 or M13 blind the session, or fewer than
     `EVENING_MIN_DAYS` (2) evenings have data. Named constants in `analyze/limits.rs` with reasons.
   - Output: one session finding `f_evening_congestion` with element and numbers per segment. The
     headline does not change unless the R8 degraded rule applies. The support pack ISP ask only
     for element `isp` and at least 3 evenings that each show it.
   - Capability: none. Cost: none on the host (report time); the extra hourly ISP list follows the
     memory rule of 0129.
3. **Scenarios.**
   1. Provider congestion (FS A8). Setup: 5 nights. Internet RTT p95 18 ms quiet, 75 ms evening;
      ISP hop 12 → 60 ms; gateway 3 → 4 ms; no loss; no own speed tests in the evening. Result:
      `f_evening_congestion`, element `isp`, numbers per segment. Surfaces: findings in web,
      Markdown, support pack ISP ask (EN and UK), advice "ask the provider about evening load".
   2. Home Wi-Fi in the evening. Setup: Wi-Fi gateway RTT 3 → 40 ms in the evening; Ethernet
      gateway flat; channel busy 65 % in the evening. Result: element `wifi`, text "the Wi-Fi
      channel is busier in the evening (neighbours)"; no ISP ask; advice "change the channel".
   3. Negative (M6, M13): own speed test every 30 minutes in the evening. Result: no finding; the
      session blind lists the reason, as today.
   4. Negative: one evening only. Result: nothing.
4. **Test plan.** Unit table for the new stage over synthetic hourly accumulators (scenarios 1-4).
   Fails on master: scenario 1 gives no RTT finding (only `pt_evening` when there are drops).
5. **Core** (closes the partial IA §9 row 11 with a segment, so the ISP ask is right). Order:
   ninth; depends on 0129 (RTT histograms change the same accumulators).

## Done when

- [ ] `f_evening_congestion` with element and per-segment numbers; named limits with reasons.
- [ ] Rows for scenarios 1-4 pass; scenario 1 fails on master; golden files do not change (or each diff entry is explained).
- [ ] Every surface: findings in web and Markdown, support pack ask EN and natural UK, advice, locales, ts-rs bindings, `dist`; FS A8 and IA §9 row 11 updated; CHANGELOG.

## How to check

`TARGET_VOLUME=lw-target-0227 scripts/ci.sh --docker`.
Files you own: `crates/lw-core/src/analyze/stages/{congestion,mod,iface_report}.rs`, `crates/lw-core/src/analyze/{accs,limits,detect}.rs`, `crates/lw-router/src/advice.rs`, `crates/lw-support-report/src/**`, `src/web/ui/src/{locale_en,locale_uk}.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `docs/{FAILURE-SCENARIOS,INCIDENT-ATTRIBUTION}.md`, `CHANGELOG.md`, `tasks/0227-*.md`.

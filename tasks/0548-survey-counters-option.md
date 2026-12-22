---
id: 0548
title: Unknown is not zero and not a bad state (survey, NTP, power save)
status: done
priority: p2
size: s
depends: 0544, 0532
branch: t3/task-0548
---

## Why

Neon audit f8 and review 0541 r1 f4. A missing nl80211 survey RX or TX counter is stored as 0.0 %, so "not measured" reads as "no airtime". Item 5 of task 0544 needs files that 0544 did not own (`lw-model` wifi types, `lw-store`, `wifi.ts`).

## Done when

- [x] The survey RX and TX fields are `Option<f64>` in the Wi-Fi channel load type (`lw-model`). A missing counter in `crates/lw-sense/src/wifi/mod.rs:353` gives `None`.
- [x] Old stored files (a number) still load and give the same report. A test row with an old file and a row with an absent field.
- [x] Readers (`lw-core` analyzer, `lw-store`, `lw-web`, `src/web/ui/src/wifi.ts`) treat `None` as not measured: no 0 % on a chart, no airtime verdict from it. ts-rs bindings under `src/web/ui/src/api/` are regenerated and committed; `dist` rebuilt.
- [x] Owned files: `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-model/src/model/wifi.rs`, `crates/lw-core/src/analyze/ingest.rs`, `crates/lw-support-report/src/facts.rs`, `crates/lw-support-report/src/i18n.rs`, `crates/lw-web/src/api/**`, `src/web/ui/src/wifi.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `testdata/golden/**`, `CHANGELOG.md`

- [x] (Open: `crates/lw-support-report/src/facts.rs:187` `!= Some(true)`; `i18n.rs:132,200`.) The support pack says an unknown NTP state is unknown, not "not synchronised" (from 0549).
- [x] An unread power-save state gives no `PowerSaveOff` ruled-out item (from 0541).
      Evidence (0595): `crates/lw-support-report/src/pack_rules/ruled_out.rs:32` (commit dc2383d5).
- [x] `meta.json` does not record an unknown clock as synchronised or not (from 0541).
      Evidence (0595): `crates/lw-model/src/model.rs:459` is `Option`; `session_run.rs:239` and `clock.rs:84-91` give `None` for unknown.
- [x] The support pack prints the smallest tick of its sessions: `min_tick_s` is now the tick of the last session (`crates/lw-support-report/src/facts.rs:161`) (arch review C f9).

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`. Golden: explain each entry.

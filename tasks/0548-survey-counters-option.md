---
id: 0548
title: Missing survey RX/TX counters are None, not 0.0 percent
status: todo
priority: p2
size: s
depends: 0544
branch:
---

## Why

Neon audit f8 and review 0541 r1 f4. A missing nl80211 survey RX or TX counter is stored as 0.0 %, so "not measured" reads as "no airtime". Item 5 of task 0544 needs files that 0544 did not own (`lw-model` wifi types, `lw-store`, `wifi.ts`).

## Done when

- [ ] The survey RX and TX fields are `Option<f64>` in the Wi-Fi channel load type (`lw-model`). A missing counter in `crates/lw-sense/src/wifi/mod.rs:353` gives `None`.
- [ ] Old stored files (a number) still load and give the same report. A test row with an old file and a row with an absent field.
- [ ] Readers (`lw-core` analyzer, `lw-store`, `lw-web`, `src/web/ui/src/wifi.ts`) treat `None` as not measured: no 0 % on a chart, no airtime verdict from it. ts-rs bindings under `src/web/ui/src/api/` are regenerated and committed; `dist` rebuilt.
- [ ] Owned files: `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-model/src/wifi.rs`, `crates/lw-core/src/analyze/**`, `crates/lw-store/src/**`, `crates/lw-web/src/api/**`, `src/web/ui/src/wifi.ts`, `src/web/ui/src/api/**`, `src/web/ui/dist/**`, `testdata/golden/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`. Golden: explain each entry.

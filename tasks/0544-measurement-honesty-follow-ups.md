---
id: 0544
title: Measurement honesty follow-ups: gateway identity key, UI text, meta clock, power save, survey counters
status: doing
priority: p1
size: m
depends: 0541
branch: t3/task-0544
---

## Why

Review 0541 r1 (`reviews/2026-12-20-0541-claude-opus-5-5-r1.md`) and the NOT DONE of the 0541 report. These items need files that 0541 did not own.

## Done when

- [ ] The shared-WAN check uses a stronger key than the gateway IPv4 (gateway MAC hash, ISP hop or public address), so two routers with the same private gateway address are two WANs (`crates/lw-core/src/analyze/stages/shared_wan.rs:42`). A test row for it.
- [ ] The web UI says "WAN reconnected", not "router rebooted", in EN and UK (`src/web/ui/src/locale_en.ts`, `locale_uk.ts`; `dist` rebuilt).
- [ ] `meta.json` `clock_synced` is not `Some(true)` when the NTP state was only a running daemon (`crates/lw-run/src/session_run.rs:237`, `crates/lw-session/src/acc.rs:144`); an unreadable state is absent.
- [ ] An unread power-save state gives no `PowerSaveOff` item (`crates/lw-core/src/pack_rules/ruled_out.rs:32`, `crates/lw-support-report/src/facts.rs:186`).
- [ ] Missing survey RX/TX is `None`, not 0.0 % (`crates/lw-sense/src/wifi/mod.rs:353`, the `ChannelLoad` type in `lw-model`). Old stored files still load.
- [ ] A row for a single-path WAN reset and a row for an old session with `of: 3`.
- [ ] Owned files: `crates/lw-core/src/analyze/stages/shared_wan.rs`, `crates/lw-core/src/pack_rules/ruled_out.rs`, `crates/lw-support-report/src/facts.rs`, `crates/lw-run/src/session_run.rs`, `crates/lw-session/src/acc.rs`, `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-model/src/model.rs`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.

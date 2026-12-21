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

- [x] The shared-WAN check uses a stronger key than the gateway IPv4 (gateway MAC hash, ISP hop or public address), so two routers with the same private gateway address are two WANs (`crates/lw-core/src/analyze/stages/shared_wan.rs:42`). A test row for it. Evidence: `analyze::tests::host_and_router::a_speed_test_on_one_path_is_own_load_on_every_path_behind_the_same_gateway` rows 5-11 (red on base: "two routers (MAC differs)" gave (0,0,1), want (0,1,0)); round 2 (review 0544 f1): public address first, then MAC, then gateway address, row "MAC differs, public address equal" (red: (0,1,0), want (0,0,1)); key order and limit in `docs/INCIDENT-ATTRIBUTION.md` A15/A15b.
- [x] The web UI says "WAN reconnected", not "router rebooted", in EN and UK (`src/web/ui/src/locale_en.ts`, `locale_uk.ts`; `dist` rebuilt). Evidence: `analyze::attribution_tests::wan_uptime::the_web_text_of_a_wan_uptime_reset_names_the_wan_reconnect` (red on base).
- [x] `meta.json` `clock_synced` is not `Some(true)` when the NTP state was only a running daemon (`crates/lw-run/src/session_run.rs:237`, `crates/lw-session/src/acc.rs:144`); an unreadable state is absent. Evidence: `acc::clock_tests::a_meta_clock_without_a_host_reading_is_not_synchronized` (lw-session, red on base: left Some(true) right None); `session_run.rs` writes `host::clock_synced()`. Round 2 (review 0544 f2): a `true` in `meta.json` counts only from a version newer than 1.1.1 (red: "meta synced by a writer before 0544, no host stream" left Some(true) right None).
- [x] An unread power-save state gives no `PowerSaveOff` item (`crates/lw-core/src/pack_rules/ruled_out.rs:32`, `crates/lw-support-report/src/facts.rs:186`). Evidence: `facts::power_save_tests::an_unread_power_save_state_is_not_ruled_out` (red on base). Round 2 (review 0544 f3): positive `IfaceReport::power_save_read`, set in `iface_report::build`; row "hand-made Wi-Fi report" (red: PowerSaveOff listed).
- [ ] Missing survey RX/TX is `None`, not 0.0 % (`crates/lw-sense/src/wifi/mod.rs:353`, the `ChannelLoad` type in `lw-model`). Old stored files still load. Moved to task 0548 (needs files outside this ownership).
- [x] A row for a single-path WAN reset and a row for an old session with `of: 3`. Evidence: `wan_uptime::a_wan_uptime_reset_on_a_single_path_gives_medium` (fails with the network.rs branch removed: Low, want Medium); `tests::not_measured` CASES rows 1-2.
- [ ] Owned files: `crates/lw-core/src/analyze/stages/shared_wan.rs`, `crates/lw-core/src/pack_rules/ruled_out.rs`, `crates/lw-support-report/src/facts.rs`, `crates/lw-run/src/session_run.rs`, `crates/lw-session/src/acc.rs`, `crates/lw-sense/src/wifi/mod.rs`, `crates/lw-model/src/model.rs`, `src/web/ui/src/locale_en.ts`, `src/web/ui/src/locale_uk.ts`, `src/web/ui/dist/**`, `CHANGELOG.md`, `docs/INCIDENT-ATTRIBUTION.md` (round 2), `crates/lw-core/src/analyze/iface.rs` (round 2)

## How to check

Full CI on the CI host. UI: `npm ci --ignore-scripts && npm run check && npm run build`.

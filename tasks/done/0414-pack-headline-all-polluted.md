---
id: 0414
title: Pack headline when every point is polluted
status: done
priority: p3
size: s
depends: 0413
branch: t3/w26-0414
---

## Why

0413 worker report (2026-12-08): in a 2+-session pack where every point is polluted (`compare::is_polluted`), the pack headline says "Waiting for enough samples to classify path health". It names no layer (no false blame), but for a finished recording it reads wrong. Want: a headline that says every measuring point was busy or faulty, so no point can confirm a network fault. Needs a new headline code in `verdict::headline`, the pack text EN and natural UK, the web UI locales. Kind: behaviour change (one sentence). Model: Sonnet.

## State table

Polluted: `compare::is_polluted` (2+ sessions, the session measured something, trust `polluted`).
A, C: clean. B, D: polluted. "Polluted cable words": "Already ruled out" and the Wi-Fi-only warning
say that the cable was on a busy or faulty point.

| Case | Pack headline | Cable words | Evening ask | Base (if other) |
|------|---------------|-------------|-------------|-----------------|
| B, D (2 sessions, all polluted) | `all_points_polluted` | - | no | `waiting` |
| 3 sessions, all polluted | `all_points_polluted` | - | no | `waiting` |
| all polluted, with cables | `all_points_polluted` | polluted | no | `waiting`, plain words |
| all polluted, DHCP server changed or other network | that evidence sentence, as before | - | - | |
| B alone (1 session: not polluted) | B's report | plain | B's findings count | |
| B, clean C with no data (one clean point) | C's report: `nothing_measured` | - | - | |
| clean A Wi-Fi, only polluted B has a cable | clean points | polluted | no | plain words |
| clean cable and polluted cable | clean points | plain | yes, when slow | |

## Done when

- [x] (also review 0413 r1 f2) Row red on base: 2+ sessions, all polluted -> the new headline code, not `waiting`.
- [x] One clean point, or one session -> headline unchanged; golden diff none.
- [x] Every surface: headline, Markdown, support pack EN and UK, web UI locales, ts-rs bindings if a type changes; CHANGELOG.
- [x] Owned files: crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/verdict/all_polluted.rs, crates/lw-core/src/verdict/tests.rs, crates/lw-core/src/pack_rules.rs, crates/lw-core/src/pack_rules/{asks,evening,faults,layers,readiness,tests}.rs, crates/lw-support-report/src/{assess,facts,i18n,lib}.rs, crates/lw-support-report/src/i18n/headline.rs, crates/lw-support-report/src/tests/{headline,wifi_only}.rs, src/web/ui/src/{format,locale_en,locale_uk}.ts, src/web/ui/dist/{format,locale_en,locale_uk}.js, CHANGELOG.md, tasks/done/0414-pack-headline-all-polluted.md
- [x] (0416 worker) When only polluted points measured a cable, the pack says "Wi-Fi-only test ... Add a wired Ethernet run" and "Tested directly via wired Ethernet at the router": the words (crates/lw-support-report/src/i18n.rs) say that the cable was on a busy or faulty point. The `RuleFacts` doc comment (pack_rules.rs) says which sessions its cable fields count.
- [x] (0416 r1 f2, f1) Add a `counted_wired` field to `RuleFacts` and remove `PackFacts::counted_cable` (one view of the facts); the evening ask (pack_rules/asks.rs:121) reads it and the `polluted_cable_only` flag goes. Do this after 0224 merges (it holds asks.rs).

## How to check

Full CI; local golden check.


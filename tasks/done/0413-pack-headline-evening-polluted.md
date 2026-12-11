---
id: 0413
title: Pack headline and evening signs leave out a polluted session
status: done
priority: p2
size: s
depends: 0412
branch: t3/w22-0413
---

## Why

Review 0412 r2 f1 (should, CONFIRMED by code reading; .git/handover/wave15/0412-opus-r2.md). Owner rule 2026-12-08: a polluted observer can neither confirm nor deny. On base too:
- `headline_report` (crates/lw-support-report/src/lib.rs:138) uses the episodes of all sessions: with 2+ sessions the pack headline can say "line" from a polluted point alone.
- The evening signs (crates/lw-support-report/src/facts.rs:58) read the findings of all sessions: a polluted point can cause or cancel the ISP `EveningCongestion` ask.
Fix: both read through the one polluted rule (`pack_rules::counted_episodes` / `is_polluted`). Kind: behaviour change (pack). Model: Sonnet.

## State table

Rule: with 2+ sessions a polluted point (`compare::is_polluted`) leaves the pack headline in full
(paths, episodes, the four incident counts, `f_degraded`) and its evening findings count for
nothing. The headline and the evening answer are the ones without that point. A, C: clean, up.
B, D: polluted unless said.

| Case | Pack headline | Evening ask / household finding | Base (if other) |
|------|---------------|---------------------------------|-----------------|
| A, B one-path line outage, C | no line | - | line |
| only B line outage (2 sessions) | single path, clean (A) | - | line |
| B alone (1 session: not polluted) | line | B's own findings count | |
| B has `f_degraded`, A, C | healthy | - | degraded |
| B has an observer, load or inconclusive incident, A, C | healthy | - | counts B's |
| every point polluted | `waiting` (no layer named) | no / no | line; B's findings count |
| B `f_evening_rtt`, A, C | - | no / no | yes / no |
| A `f_evening_rtt`, B `f_lan_evening`, C | - | yes / no | no / yes |
| A `f_evening_rtt`, clean B `f_lan_evening`, C | - | no / yes | |

## Done when

- [x] Rows red on base: clean A ok, polluted B line episodes -> headline does not name the line; polluted B evening findings -> no EveningCongestion ask, and they do not cancel a clean one.
- [x] One-session pack and all-clean packs unchanged; golden diff none or explained.
- [x] Owned files: crates/lw-core/src/pack_rules/evening.rs, crates/lw-core/src/pack_rules/layers.rs, crates/lw-support-report/src/facts.rs, crates/lw-support-report/src/lib.rs, crates/lw-support-report/src/tests/headline.rs, crates/lw-support-report/src/tests/wifi_only.rs, CHANGELOG.md, tasks/done/0413-pack-headline-evening-polluted.md

## How to check

Full CI; local golden check.

## Result

`LayerIncidents::counted_sessions` (pack_rules/layers.rs) gives the sessions that are not
`compare::is_polluted`. `headline_report` and `EveningSigns::from_sessions` read it.
Golden diff: none on the CI host; the local fixtures need the local golden check.

Open: with every point polluted the headline is `waiting`. A sentence of its own needs a new
headline code in `verdict`, the pack translation and the UI. Still read from all sessions (not in
this task): the load and observer counts of the pack rules, DHCP change and router reset evidence.

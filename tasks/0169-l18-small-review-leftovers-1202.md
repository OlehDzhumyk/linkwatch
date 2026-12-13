---
id: 0169
title: L18: small leftovers of the review of 6e80c0b..bc05c78
status: dropped
priority: p3
size: s
depends: 
branch:
---

## Why

Opus review 2026-12-02, Should fix. Items:
1. `crates/lw-support-report/src/i18n/ask.rs:68`: wrong Ukrainian plural ("лише 1 збоїв" is locked in by a test).
   Use the right plural form per count. `line_n` counts incidents but the list has one time per
   episode (a 2-path incident gives 2); the list stops at 5, so "only the 8 outage(s)" can show 5
   times. Make the count and the list say the same thing. (Related to 0162: do it after 0162.)
2. `crates/lw-run/src/tick/overrun.rs:44,50` (PLAUSIBLE): one late tick resets the on-time count; a pattern of
   4 on time and 1 late never clears the host-stall mark, so a real outage gets only the non-urgent
   alert. Write the failing input as a test first; if it fails, clear the mark on a share of ticks on
   time inside a window; if it does not, say so and close the item.
3. `support_report/mod.rs:620` and `incident_rows.rs:23-38` keep "which episodes prove the line" in a
   surface (PLAUSIBLE layer drift, ADR 0001). Decide with the Opus coordinator: move into lw-core
   or write a one-line reason in the file. Do not move without the decision.
Model: Sonnet. Kind: behaviour change for items 1-2 (golden diff explained per entry).

## Done when

- [ ] A test row per item fails first. UK strings natural (never Russian). Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0169 scripts/ci.sh --docker` passes.

## Dropped

Item 1: uk_plural in crates/lw-support-report/src/i18n/ask.rs (the line_n count check moved to task 0516, C1). Item 2: STALL_CLEAR_ON_TIME_TICKS (crates/lw-core/src/classify/limits.rs:82) and crates/lw-run/src/tick/verdict_track_props.rs (0365). Item 3: counted_episodes is in lw-core pack_rules.

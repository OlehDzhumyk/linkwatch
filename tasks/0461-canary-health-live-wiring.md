---
id: 0461
title: 0435b: canary health live wiring (readiness event from main.rs, tick health input, LiveSnapshot and AlertEntry field)
status: todo
priority: p1
size: m
depends: 0435, 0228, 0457
branch: t3/w76-0461
---

## Why

Split from 0435 on 2026-12-09 (worker w59 blocked report): the live part touches `crates/lw-run/src/tick.rs` (0228), `crates/lw-run/src/session_run.rs` (0457), `crates/lw-run/src/tick/verdict_track.rs`, `crates/lw-live/src/lib.rs`, `src/main.rs`. Part a (0435) builds the pure rule, the alert text and the report and daily marks. Decision: readiness reaches the run as an argument from `main.rs` (lw-run must not import lw-check). Kind: behaviour change. Model: Sonnet.

## Done when

- [ ] The run records the readiness level at start as an `EventKind::Readiness` event (written next to `Start` in session_run.rs), passed in from `main.rs`.
- [ ] `verdict_track.rs` gives `OutageAlert::fire` the live health input (readiness, host alerts in the near window, `host_stalled`) and uses the 0435 rule.
- [ ] `LiveSnapshot` and `AlertEntry` carry the canary mark; the Now view and the alert show it, EN and UK; ts bindings and `dist` committed.
- [ ] Test that fails on master (live): a Wi-Fi outage alert with a `driver_reset` host alert in the near window, or readiness NO-GO, says "canary not healthy" and blames no network; GO and no host alert gives "canary healthy".

## How to check

Full CI on the CI host; local golden check (coordinator).

## Follow-ups from 0435 r2 (reviews/2026-12-10-0435-claude-opus-5-5-r2.md)

- f6: retention can delete day 1 of a run longer than the retention age; a day rebuilt after a restart then gets "unknown" (never a false healthy). Carry the readiness in the previous daily summary or in the session meta.
- f7: the global SEEN memo in `crates/lw-session/src/daily_canary.rs` holds its lock during file reads and never drops entries.
- f8: UK reason `observer_polluted` repeats "в цьому сеансі" in one line.

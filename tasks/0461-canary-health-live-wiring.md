---
id: 0461
title: 0435b: canary health live wiring (readiness event from main.rs, tick health input, LiveSnapshot and AlertEntry field)
status: done
priority: p1
size: m
depends: 0435, 0228, 0457
branch: t3/w76-0461
---

## Why

Split from 0435 on 2026-12-09 (worker w59 blocked report): the live part touches `crates/lw-run/src/tick.rs` (0228), `crates/lw-run/src/session_run.rs` (0457), `crates/lw-run/src/tick/verdict_track.rs`, `crates/lw-live/src/lib.rs`, `src/main.rs`. Part a (0435) builds the pure rule, the alert text and the report and daily marks. Decision: readiness reaches the run as an argument from `main.rs` (lw-run must not import lw-check). Kind: behaviour change. Model: Sonnet.

## Done when

- [x] The run records the readiness level at start as an `EventKind::Readiness` event (written next to `Start` in session_run.rs), passed in from `main.rs`.
      Evidence (2026-12-13): crates/lw-model/src/model.rs:349; crates/lw-run/src/session_run.rs:92 (readiness_loop); b71c779e.
- [x] `verdict_track.rs` gives `OutageAlert::fire` the live health input (readiness, host alerts in the near window, `host_stalled`) and uses the 0435 rule.
      Evidence (2026-12-13): crates/lw-run/src/tick/verdict_track.rs:7-12 (`canary_health::Facts`, `read_canary`).
- [x] `LiveSnapshot` and `AlertEntry` carry the canary mark; the Now view and the alert show it, EN and UK; ts bindings and `dist` committed.
- [x] Test that fails on master (live): a Wi-Fi outage alert with a `driver_reset` host alert in the near window, or readiness NO-GO, says "canary not healthy" and blames no network; GO and no host alert gives "canary healthy".
      Evidence (2026-12-13): crates/lw-run/src/tick/canary_live_tests.rs.

## How to check

Full CI on the CI host; local golden check (coordinator).

## Follow-ups from 0435 r2 (reviews/2026-12-10-0435-claude-opus-5-5-r2.md)

- f6: retention can delete day 1 of a run longer than the retention age; a day rebuilt after a restart then gets "unknown" (never a false healthy). Carry the readiness in the previous daily summary or in the session meta.
- f7: the global SEEN memo in `crates/lw-session/src/daily_canary.rs` holds its lock during file reads and never drops entries.
- f8: UK reason `observer_polluted` repeats "в цьому сеансі" in one line.

## Decisions (0461 backend, worker w76)

- Readiness reaches the run as `RunOpts::readiness`, a `watch::Receiver<Option<StartReadiness>>`
  (`ReadinessFeed`): the start check runs beside the run and ends seconds after the start
  (`cli/start_check.rs`, task 0419), so a plain value at start does not exist. Each finished check
  (also the repeat of task 0449 and one that a person asks for) writes one `Readiness` event; the
  level of the run at a time is the newest event of that run (`lw-session/src/readiness.rs`).
- A run with a `Start` and no `Readiness` after it is "unknown", not the level of the run before
  (a check that timed out after a restart). Before the first `Start` that was read, the level that
  the newest earlier daily summary carries holds (f6, `DailySummary.readiness`, add-only, no step
  of `DAILY_SCHEMA_VERSION`; older v2 files have no field: unknown).
- The live mark of the alert: readiness, host alerts from 30 s before the start of the bad run to
  now, and the stall of the alert gate (the proof gate of task 0371 decides when a stall stops
  counting). The mark of the Now view: the same facts for the tick alone. The facts come from the
  live state (`LiveSnapshot::readiness`, the recent events): no file read in the tick.
- The alert of a host stall keeps its own words (they name the host, not the network) and adds
  the canary line; every other not-healthy alert has the canary words of task 0435.
- The API mark is `DailyCanary` (`healthy`, `reason`; `null` is unknown), the stored form that the
  daily summary and the bundle already use. `CanaryMark` of the report is in `lw-web` and cannot
  be used by `lw-live`.
- f7: the memo reads day files outside its lock, drops folders that are gone and keeps at most 4
  sessions (the least recently asked goes).

## 0461 UI (done on t3/w87-ui)

- The Now view line of the mark (`StatusResponse.canary`), EN and UK; the alert list shows
  `AlertEntry.canary`.
- f8: UK `observer_polluted` repeats "в цьому сеансі" in one line.
- `dist`.
- Decisions (w87): no mark (field absent, or `null`) and stale data show no line, never "healthy".
  The line is made by `now.ts` after `#hero-alert` (index.html is not in this branch). An alert row
  adds "Canary healthy" or, for a not healthy mark, only the reason (the Rust title says "canary not
  healthy"). The row tone is the alert kind only (review r2 f1: ntfy sends the same alert as urgent;
  a lower tone needs one Rust rule for ntfy and web: follow-up). Test: `src/web/ui/test/canary_live.mjs`.

## 0461 backend items 1 and 4 (done after the owner added the 2 files)

- `src/cli/start_check.rs` gives the level of each finished run (`Started::readiness`, a
  `watch::Receiver`); `src/main.rs` passes it as `RunOpts::readiness`.
- `crates/lw-session/src/acc.rs` keeps a `Runs` scan, so `load`, `LiveSession` and the web fill
  `Report.readiness` in one place. Decision: the report value is the worst level of the runs that
  hold a time of the report (`Runs::over`): `NO-GO` in any run is `NO-GO`; else a run without a
  level makes it unknown; a windowed load that did not read the `Start` of its first run is unknown.

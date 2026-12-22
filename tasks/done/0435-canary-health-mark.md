---
id: 0435
title: Canary health mark next to every answer (Now, alerts, statistics)
status: done
priority: p1
size: m
depends: 0419, 0420, 0270
branch: t3/w59-0435
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), section 3.0, gap G18. Owner 2026-12-08: the canary answer is trustworthy only because
the canary host is well configured. Every answer must show the canary's own health next to it.
Today the facts exist in three places: readiness (`crates/lw-check/src/readiness.rs`), Observer
Trust of a report (report only), and the live host-stall mark (`LiveVerdict::host_stalled`). No surface joins
them. Model: Sonnet. Kind: feature; no new verdict or cause.

## Done when

- [x] One pure rule `crates/lw-core/src/verdict/canary_health.rs` with two inputs. Live (Now view, alerts): the readiness event at start is `GO` or `GO WITH CAVEATS`, the tick is not host-stalled (`host_stalled`), and no `HostAlert` event (a point event; it has no clear) falls from `HOST_NEAR_BEFORE_S` (30 s) before the tick to `HOST_NEAR_AFTER_S` (15 s) after it (the analyzer's near window, `crates/lw-core/src/analyze/windows.rs`; docs/design/canary-mark-and-stats.md §2 after 0451 merges). Report (report and statistics surfaces): the same plus Observer Trust is not `polluted`. The tick never computes Observer Trust.
      Evidence (2026-12-13): crates/lw-core/src/verdict/canary_health.rs and canary_health_tests.rs (bd82a63e).
- [x] The run records the readiness level at start as an event, if it is not recorded today (additive).
      Evidence (2026-12-13): `EventKind::Readiness`, crates/lw-model/src/model.rs:349; written by crates/lw-run/src/session_run.rs (readiness_loop, line 92), task 0461.
- [x] The Now view, the outage alert (0420) and the statistics view (0429) show the mark; when not healthy they say "canary not healthy" with the reason, EN and UK, and do not blame the network.
      Evidence (2026-12-13): src/web/ui/src/now.ts, events.ts, stats.ts, report.ts (canary); UI tests src/web/ui/test/canary.mjs and canary_live.mjs; 6493af1e, c6501d24.
- [x] Test that fails on master (live): a Wi-Fi outage alert while a `driver_reset` host alert is open, or with readiness `NO-GO` at start, says "canary not healthy" and blames no network; with readiness `GO` and no open host alert it gives the Wi-Fi answer with "canary healthy".
      Evidence (2026-12-13): crates/lw-run/src/tick/canary_live_tests.rs (0461).
- [x] Test that fails on master (report): a session with `polluted` Observer Trust gives "canary not healthy" in the report and statistics data; a clean session gives "canary healthy".
      Evidence (2026-12-13): `a_polluted_report_is_not_healthy_and_a_clean_one_is`, crates/lw-core/src/verdict/canary_health_tests.rs:53.
- [x] Web UI chain (design 4.1): not parallel with another UI task; `npm ci --ignore-scripts && npm run check && npm run build`, commit `dist`.
      Evidence (2026-12-13): bd82a63e and 0461 UI (c6501d24, d08046f4); src/web/ui/test/canary.mjs.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
      Evidence (2026-12-13): process rule of the wave A merge order; merged (bd82a63e).
- [x] Owned files: crates/lw-core/src/verdict/canary_health.rs, crates/lw-run/src/readiness_event.rs, crates/lw-run/src/tick/outage_alert.rs, crates/lw-web/src/**, src/web/ui/**, tasks/0435-*.md, crates/lw-run/src/lib.rs, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs
      Evidence (2026-12-13): a file list, not a check.

## How to check

Full CI; UI check and build; local golden check.

## Part A (branch t3/w59-0435) and live part: task 0461

Coordinator decision 2026-12-09: this branch is part A. The live wiring is task 0461 (after 0228
and 0457). Boxes of "Done when" that stay open here: the live test, the run writing the readiness
event, the Now view and the outage alert (the words exist: `alert_text::outage_with_canary`).

State of the rule (hard cases, one table in `canary_health_tests.rs`): a host alert 31 s before
the tick is outside, 30 s before and 15 s after are inside; `GO WITH CAVEATS` is healthy; no
readiness event (old session) is `unknown`: neither healthy nor not healthy, and any fact against
the host still gives `not_healthy`; a host-stalled tick is `not_healthy`; polluted trust with a
live `GO` is healthy live and `not_healthy` in the report.

## Follow-ups

- 0461 (live): the run writes `EventKind::Readiness` at start (level from `main.rs`, not from
  `lw-check`: layer rule); the tick builds `Facts` (host alerts of the near window, `host_stalled`)
  and calls `canary_health::live`; `LiveSnapshot` and `AlertEntry` carry the mark; `outage_alert`
  calls `alert_text::outage_with_canary`; the Now view shows it.
- 0461 (report): the loader (`analyze/ingest.rs`, `stages/summary.rs`, not owned here) fills
  `Report.readiness` from the event. Until then every report that is not `polluted` says
  `unknown`, never `healthy`.
- 0461 (recovery text): `alert_text::recovery` quotes the layer sentence of the alert. After a
  `not_healthy` alert it names a layer; decide the words with the owner.
- The report headline (`verdict::headline`) is unchanged for a `not_healthy` report: the web
  report shows the mark line next to it that says to treat the network answer above with doubt
  (review r1 f1, option a). Option b, a headline that yields to the mark, stays for the owner in
  0461 (size M, golden review).
- The Markdown report and the support pack do not show the mark yet.
- Daily: a host alert within 30 s of midnight is not seen on the neighbouring day (the day is read
  alone); the readiness event is looked up in the older days of the same session (no limit).
- 0429 (statistics view) reads `DailyOutage.canary`; `None` means "canary health unknown".
- 0429 (statistics view): a v2 outage keeps `kind: network` and `attribution: network` next to
  `canary: {healthy: false}`. The view must apply the canary mark before it counts network blame
  (spec §2.2, Blame row "canary not healthy") (review r1 f3).
- Daily readiness lookup (review r1 f2, fixed): the newest readiness event at or before the outage,
  in the same session folder only, back to its first day (no cap of days). A restart within 12 h
  writes a new event, so later outages use it (`lw-run/src/session_choice.rs` `CONTINUE_WITHIN_S`).
  The daily task builds one day per call, so `daily_canary.rs` keeps an in-process memo per session
  folder (closed days only); each day is read once per process, not D x D times. The memo lives
  until the process ends; a session folder that is rewritten in place while the process runs would
  show old readiness events (not a case of the data flow today).

---
id: 0504
title: "Release cleanup A: docs, limits rows, web UI and locale nits"
status: blocked
priority: p1
size: m
depends: 0502
branch: t3/task-0504-cleanup-docs-ui
---

## Why

Follow-ups of the 2026-12-10 wave (HANDOFF "Follow-ups for the cleanup batch") and the open UI
and docs lines of tasks 0403 and 0482. Docs, UI words and locale only; no rule changes.
Kind: cleanup. Model: Sonnet.

## Done when

- [x] docs/LIMITS.md rows: owner (a) captive portal, (b) a computer that moves between networks
      (text in tasks/0482 line 37); 0499 rows (report-0499 "## LIMITS"); 0501 row (report-0501
      "## LIMITS line"); 0494 r1 f3 cookie rule and the many-address peer (also INSTALL.md).
- [x] docs/INCIDENT-ATTRIBUTION.md: 0496 suspend and overlap rows and threshold table; 0502 r1 f3
      (row 72 "at most 60 s", a `DRIVER_RESET_RECOVER_MAX_S` threshold row).
- [x] docs/FAILURE-SCENARIOS.md D-row for fs_d07 clock step (0497 worker).
- [x] docs/web-token.md:158 wording (0494 r1 f2).
- [ ] 0403: f2 report.ts one-path and 30-day limit lines; f3 locale_uk.ts "самого" -> "цього".
      f3 done. f2 blocked: the report response has no `coverage_limits`; adding it needs
      crates/lw-core/src/analyze/export.rs (task 0505 files). See tasks/0403.
- [x] 0482: 0461 r2 f4 canary style and slot; f5 not-healthy line; 0461 follow-up closed with a
      reason; 0261 r2 f1 row; 0437 r2 f1 UK words; 0437 r2 f2 reason in the task text.
- [x] 0496 `a_suspend` locale text (EN and natural UK). The Rust Msg text in
      attribution/candidates.rs (task 0505 files) still says "during the outage"; changing it
      changes the `synthetic-host-rules` snapshot text.
- [x] b11 r3: "while the clock is new" -> "newly synced" (Msg f_retention_age_waits_slow, locale keys, lw-check); kept.rs counts bundles by `RetentionDeletion.bundle`; events.ts counts bundle rows without the field.
- [x] Tick each done line in tasks 0403 and 0482.

## How to check

UI check and build (`npm ci --ignore-scripts && npm run check && npm run build`, dist committed);
`FULL=1 ak ci remote` GREEN.

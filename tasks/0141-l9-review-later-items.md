---
id: 0141
title: L9: later items of the quality review of 76cb64e..893adbd
status: doing
priority: p2
size: s
depends: 0125
branch: t3/task-0141-l9-fixes
---

## Why

Smaller accuracy and clarity items that the review ranked "later".

## Done when

- [ ] `run/tick.rs`: when the overrun hold expires, the alert carries an observer mark (no network blame for a host stall).
- [ ] `analyze/minutes.rs`: a re-opened minute weights its old median by its sample count.
- [ ] `support_report/incident_rows.rs`: the local time shows the date when it differs from the UTC date; `load_eps_ts` shows session time.
- [ ] `support_report/redact.rs`: `replace_case_insensitive` is linear.
- [ ] `web/api/tests/report.rs`: the permit test drops the handler future directly, not by timing.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Explain any golden diff entry by entry (ADR 0003).

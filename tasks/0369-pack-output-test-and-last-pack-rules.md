---
id: 0369
title: "A committed pack-output test, and the last rules in the pack crate move to lw-core"
status: todo
priority: p2
size: s
depends: 0367
branch:
---

## Why

Review 0367 Opus r1 f1 (2026-12-07): no committed test pins the support-pack ask words. A swap of two
codes or i18n calls in `AskWords::words` (`crates/lw-support-report/src/asks.rs`) keeps CI green. The
0367 worker proved equal output with temporary tests that are on no branch.
The 0367 worker also found rules that are still in the pack crate.

## Done when

- [ ] A table or snapshot test in `lw-support-report`: for each `AskKind`, the code, severity, target and
      EN and UK summary; the evening-surge finding; the 3 point-status words. A swapped code fails it.
- [ ] `points.rs` `pick_primary_iface`, `single_session_row`, `measured_hours` move to `lw-core` (or task 0296 takes them; say which).
- [ ] `incident_rows.rs` `RowOrder`, `names_line`, `outage_paths` and the passive-scope security note condition in `asks.rs` move to `lw-core` `pack_rules`.
- [ ] No golden change; pack output equal for every committed fixture (a committed test, not a temporary one).

## How to check

`ak check fast`; full CI on the CI host.

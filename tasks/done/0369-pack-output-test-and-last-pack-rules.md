---
id: 0369
title: "A committed pack-output test, and the last rules in the pack crate move to lw-core"
status: done
priority: p2
size: s
depends: 0367
branch: t3/w7-pack
---

## Why

Review 0367 Opus r1 f1 (2026-12-07): no committed test pins the support-pack ask words. A swap of two
codes or i18n calls in `AskWords::words` (`crates/lw-support-report/src/asks.rs`) keeps CI green. The
0367 worker proved equal output with temporary tests that are on no branch.
The 0367 worker also found rules that are still in the pack crate.

## Done when

- [x] A table or snapshot test in `lw-support-report`: for each `AskKind`, the code, severity, target and
      EN and UK summary; the evening-surge finding; the 3 point-status words. A swapped code fails it.
      (`src/tests/ask_words.rs`; the router/DNS code swap failed it on the CI host.)
- [x] `points.rs` `pick_primary_iface`, `single_session_row`, `measured_hours` move to `lw-core` (or task 0296 takes them; say which).
      `measured_hours` is `pack_rules::measured_hours`. Task 0296 takes `pick_primary_iface` and
      `single_session_row`: it makes one `SessionRow` builder for compare and the pack, so a move now
      would be deleted there.
- [x] `incident_rows.rs` `RowOrder`, `names_line`, `outage_paths` and the passive-scope security note condition in `asks.rs` move to `lw-core` `pack_rules`.
      (`RowOrder`, `AskTimes` with `names_line` and `OutagePaths`, `passive_scope_only`.)
- [x] No golden change; pack output equal for every committed fixture (a committed test, not a temporary one).
      `tests::golden_packs` with `testdata/golden/<name>/pack-hashes.txt` (new files, no `expect*` or
      `snapshot*` change). `local-*` sessions: run it with `LINKWATCH_UPDATE_GOLDEN=1` on commit 915bbb7
      (the test, no pack code change), then without it on the head.

## How to check

`ak check fast`; full CI on the CI host.

---
id: 0361
title: "One printed dBm rule in the web UI, detect.rs and the pack status; Ukrainian plural in pack asks"
status: done
priority: p2
size: s
depends: 0352, 0350
branch: t3/w8-ui
---

## Why

Wave 12 review (Opus r1 of 0352 f3-f5, of 0329 f6). 0352 made `verdict::printed_dbm` the one rule
for Rust text near -75 dBm. Other surfaces still round on their own.

## Done when

- [x] f3: `src/web/ui/src/report.ts` and `sessions.ts` print a signal near -75 dBm as the rule reads
      it (from the binding of 0347 or the API value); the web compare table shows the real observer
      count of a session without ticks and no span as hours. `analyze/detect.rs` `f_iface_sig` uses
      `printed_dbm`.
- f4 and f5 (pack status dBm, Ukrainian plural in pack asks) moved to task 0373 (wave 8: pack files are in the analyzer stack).
- [x] f6: one doc line on `SynthSession::create` (`crates/lw-store/src/synth.rs:88`): it compresses
      old day files of an existing folder.
- [x] `crates/lw-core/src/analyze/detect.rs:293` `busy_med > 50.0` reads `lw_model::limits::BUSY_CROWDED_PCT`
      or a named detector constant with a reason (0347 report, 2026-12-07).
- [x] `lw_core` attribution `BUSY_CHANNEL_PCT` (70) reads `lw_model::limits::BUSY_CONGESTED_PCT`: one rule, one
      definition (0347 Opus r1 f1, 2026-12-07).
- [x] `src/web/ui/src/status.ts:22` `limitVars()` returns a typed `LimitVars` object with fixed keys, not
      `Record<string, string>`; `site.ts:124` reads fields (arch review 9 f2, 2026-12-07).
- [x] `src/web/ui/src/audit.ts:51` the `.rec` text gets the same limit tokens as `.evidence` (arch review 9 f3).
- [x] A row for each item fails on master. No golden change, or each entry explained.

## How to check

`npm run check && npm run build` (commit dist), then full CI.

## Result

Rows that failed on bcd4940: `checkPrintedDbm` in `src/web/ui/test/views.mjs` (report tile, compare
signal, compare hours, compare observer count, advice action token: 5 failures) and
`detect::printed_signal::the_interface_line_prints_the_signal_as_the_one_dbm_rule` (-74.6 printed
-75). No failing row is possible for the three pure refactors (same values): `BUSY_FINDING_PCT` =
`BUSY_CROWDED_PCT` (50, both detect.rs uses), `BUSY_CHANNEL_PCT` = `BUSY_CONGESTED_PCT` (70),
typed `LimitVars` (tsc checks the keys), and the synth doc line. The UI `printedDbm` (status.ts)
reads the weak limit from `/api/limits`; its 0.1 step is the one-decimal resolution, as
`ABOVE_WEAK_PRINT_STEP_DB` (the limits API does not send that constant). The advice action needed
a text with a limit token to show the change: `advice.wifi_weak.rec` now names the weak limit.
`printed_dbm` signature unchanged (task 0373). No golden change expected (`f_iface_sig` args are
checked: no f_iface_sig in any golden snapshot prints -75, so none changes).
UI copy of printed_dbm until task 0377. Round 2 (review 0361 r1 F1): the copy rounds a whole-dBm
tie to even as Rust `{:.0}` does; `checkPrintedDbmParity` (-74.5, -72.5, -74.6, -75.0, -75.5,
-74.75, -74.96) uses the strings that the Rust row in `detect_tests.rs` prints (F5: the row moved
there).

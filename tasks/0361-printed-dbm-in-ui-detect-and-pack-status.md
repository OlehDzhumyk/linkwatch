---
id: 0361
title: "One printed dBm rule in the web UI, detect.rs and the pack status; Ukrainian plural in pack asks"
status: todo
priority: p2
size: s
depends: 0352, 0350
branch:
---

## Why

Wave 12 review (Opus r1 of 0352 f3-f5, of 0329 f6). 0352 made `verdict::printed_dbm` the one rule
for Rust text near -75 dBm. Other surfaces still round on their own.

## Done when

- [ ] f3: `src/web/ui/src/report.ts` and `sessions.ts` print a signal near -75 dBm as the rule reads
      it (from the binding of 0347 or the API value); the web compare table shows the real observer
      count of a session without ticks and no span as hours. `analyze/detect.rs` `f_iface_sig` uses
      `printed_dbm`.
- [ ] f4: `printed_dbm` takes the limit; the pack status at -67 dBm (`DEGRADED_SIGNAL_DBM`,
      `points.rs:42`) prints -67.4 so that it reads as degraded.
- [ ] f5: pack ask texts with a count (`i18n/ask.rs` :80, :83, :101, :117, :120) use the Ukrainian
      plural forms for n = 2..4 and 5+.
- [ ] f6: one doc line on `SynthSession::create` (`crates/lw-store/src/synth.rs:88`): it compresses
      old day files of an existing folder.
- [ ] `crates/lw-core/src/analyze/detect.rs:293` `busy_med > 50.0` reads `lw_model::limits::BUSY_CROWDED_PCT`
      or a named detector constant with a reason (0347 report, 2026-12-07).
- [ ] `lw_core` attribution `BUSY_CHANNEL_PCT` (70) reads `lw_model::limits::BUSY_CONGESTED_PCT`: one rule, one
      definition (0347 Opus r1 f1, 2026-12-07).
- [ ] `src/web/ui/src/status.ts:22` `limitVars()` returns a typed `LimitVars` object with fixed keys, not
      `Record<string, string>`; `site.ts:124` reads fields (arch review 9 f2, 2026-12-07).
- [ ] `src/web/ui/src/audit.ts:51` the `.rec` text gets the same limit tokens as `.evidence` (arch review 9 f3).
- [ ] A row for each item fails on master. No golden change, or each entry explained.

## How to check

`npm run check && npm run build` (commit dist), then full CI.

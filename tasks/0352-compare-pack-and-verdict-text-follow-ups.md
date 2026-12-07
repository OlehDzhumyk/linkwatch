---
id: 0352
title: "Compare, pack and verdict text: small follow-ups of 0281 and 0300"
status: done
priority: p3
size: s
depends:
branch:
---

## Why

Open Follow-ups of done tasks 0281 and 0300. Each is small; together they are one pass over the
compare table, the support pack and one doc line.

## Done when

- [x] 0281: the measured rule lives once. `lw-support-report/src/points.rs::has_measured_time`
      reads `SessionRow.measured` (`crates/lw-core/src/compare.rs`) instead of its own copy.
- [x] 0281: the Markdown compare row prints the real `observer incidents` count for a session
      without ticks (now `known()` blanks it, `compare.rs:497`); a row fails on master.
- [x] 0281: decide whether the `hours` column says "no data" for such a session; record it here.
      Decision: yes. The Markdown cell says "no data", as the pack does (task 0268: the session
      span is not measured time). The JSON `hours` field does not change.
- [x] 0300 R7: `incident_rows.rs` `AskStamps::from_episodes` never says "on the one monitored path"
      when a quoted beyond-router episode had two paths; the exact text is the worker's choice. A row
      with two two-path line episodes and one one-path episode fails on master.
- [x] 0300 R8: the `verdict/mod.rs` module doc (rule 2) names the tie order of `tally`
      (`SinglePath`, then `Mixed`, lose every tie); it says only `Mixed` now.
- [x] 0293 r1 f5: a weak-signal sentence never shows a dBm value that reads as weak while the
      predicate says not weak (verdict, `markdown.rs`, `compare.rs`, `render.rs` round with `{:.0}`):
      compare and print the same rounded value, or print one decimal; a row at -74.6 fails on master.
- [x] No golden change, or each entry explained.

## How to check

`TARGET_VOLUME=lw-target-0352 sh scripts/verify-changed.sh`, then full CI.

## Follow-ups (not in the files of this task)

- `analyze/detect.rs` (`f_iface_sig`) still prints the signal median with `{:.0}`: -74.6 shows as
  "-75". The sentence makes no weak or not-weak claim. Use `verdict::printed_dbm`.
- Web UI: `report.ts` and `sessions.ts` round the signal with `Math.round`. The web compare table
  blanks the observer count of a session without ticks and still shows its span as hours.

---
id: 0348
title: "Pack status limits named in pack_limits.rs; one availability band shared with the UI; bufferbloat boundary row"
status: done
priority: p2
size: s
depends: 0346
branch: t3/task-0348-on-base
---

## Why

Architecture review 6 (2026-12-07) f4, f13. `crates/lw-support-report/src/points.rs` decides the
point status with bare literals (for example `availability_pct < 99.8`, `points.rs:39`). The web
UI calls an availability of 99.9 % or more "good" (`src/web/ui/src/status.ts:13`). The two
surfaces disagree for 99.8 to 99.9 %. `pack_limits.rs::is_bufferbloat` has no boundary row.

## Done when

- [x] Decision (owner, before code): one availability band for pack and UI, 99.8 or 99.9.
      Owner 2026-12-07: 99.9 (the UI value). This is
      a behaviour change on one surface; the task records the choice and the reason.
- [x] Every status literal of `points.rs` is a named constant in `pack_limits.rs` with a reason.
- [x] The pack and the UI read the one band (the UI through the 0347 binding, or a note in 0347).
      The pack reads `lw_model::limits::GOOD_AVAILABILITY_PCT`; `status.ts` keeps a copy that cites
      it, and 0347 says its binding carries the band.
- [x] A row at the band boundary on each side; a row at the `is_bufferbloat` boundary; each fails
      when the comparison changes (`<` to `<=`).
- [x] Golden diff: each entry explained, if any (golden-diff-explainer). No entry: no file of
      `testdata/` changed, and no golden snapshot holds a pack point status.
- [x] Arch review 7 f5: the bare literals of `crates/lw-support-report/src/lib.rs` (`max_hours < 2.0` twice, `>= 6.0`, `overlap_hours >= 2.0`, uptime `>= 3600`) are named constants in `pack_limits.rs` with a reason. Task 0349 then moved these rules into the core, so the constants are in `crates/lw-core/src/pack_rules/limits.rs` (a rule and its limit stay together).

## How to check

`TARGET_VOLUME=lw-target-0348 sh scripts/verify-changed.sh`, then full CI.

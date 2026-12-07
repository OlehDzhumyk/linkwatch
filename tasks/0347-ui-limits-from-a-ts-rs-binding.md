---
id: 0347
title: "UI tone thresholds and tip values from a ts-rs Limits binding"
status: done
priority: p2
size: s
depends: 0346, 0345
branch: t3/task-0347-on-base
---

## Why

Architecture review 6 (2026-12-07) f3; also the open Follow-up of task 0131. The web UI keeps
its own copies of the Rust limits: `src/web/ui/src/status.ts` signal tone (`-67`, `-75`), busy
tone (`50`, `70`), availability tone (`99.9`, `99`), and the same numbers in the tip texts of
`locale_en.ts` and `locale_uk.ts`. The pack copy of -67 is `DEGRADED_SIGNAL_DBM`
(`crates/lw-support-report/src/pack_limits.rs`). A change in Rust leaves the UI on the old
boundary. Depends on 0346 (limits in `lw-model`) and 0345 (the UI file split) to avoid conflicts.

## Done when

- [x] One exported `Limits` type (ts-rs binding in `src/web/ui/src/api/`) carries the values the UI
      shows; the API sends it once (status or a small endpoint).
- [x] `status.ts` tones and the tip texts read the binding; no numeric threshold literal stays in
      `status.ts` or in the locale texts.
- [x] A test asserts that the `Limits` values the API sends equal the Rust constants (a binding
      carries types, not values); the generated binding file is committed.
- [x] The binding carries `lw_model::limits::GOOD_AVAILABILITY_PCT` (99.9, the one band of pack
      and UI, owner 2026-12-07, task 0348); `availTone` reads it.
- [x] `pack_limits::POOR_AVAILABILITY_PCT` (99.0) and the UI copy of that value come from one
      constant (wave 4 Opus review of 0348, 2026-12-07).
- [x] Values unchanged: the UI shows the same tones as before for the same data.
- [x] `npm run check && npm run build` green; `dist` committed.

## How to check

`TARGET_VOLUME=lw-target-0347 sh scripts/verify-changed.sh`; from the repo root
`npm ci --ignore-scripts && npm run check && npm run build`; then full CI.

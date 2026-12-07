---
id: 0353
title: "Test gaps of old reviews: session debounce, one-path change, status verdict, hold pair"
status: todo
priority: p3
size: s
depends:
branch:
---

## Why

Open Follow-ups of done tasks 0316 and 0322 (second-family review nits). Each is a missing row;
one item is a test-only type cleanup.

## Done when

- [ ] 0316: a row shows that `Opts::for_session` (`crates/lw-core/src/analyze/opts.rs`) takes
      `debounce_ticks` from the session `meta.config.classify`; it fails if the line is dropped.
- [ ] 0322: a tick-loop row where the verdict stays and `one_path` changes: the caveat follows,
      with no verdict-change event.
- [ ] 0322: the web one-path caveat test (`crates/lw-web/src/api/tests/report.rs`) also asserts
      the `/api/status` verdict.
- [ ] 0322: the `OverrunHold` tests in `crates/lw-run/src/tick/overrun.rs` use `LiveVerdict`, not
      `(Verdict, bool)` tuples, if the hold API takes `LiveVerdict`; else record why the pair stays.
- [ ] No golden change; no assert removed.
- [ ] Arch review 7 f9: a `classify/tests.rs` row: a late tick does not enter the loss window (now only in `lw-run` stall_tests).
- [ ] Arch review 7 f4: `docs/ANALYSIS-MAP.md` D1-D13 cite functions, not line numbers (many are stale after 0341); D1 says one function.

## How to check

`TARGET_VOLUME=lw-target-0353 sh scripts/verify-changed.sh`.

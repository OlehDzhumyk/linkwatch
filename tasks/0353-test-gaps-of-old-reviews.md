---
id: 0353
title: "Test gaps of old reviews: session debounce, one-path change, status verdict, hold pair"
status: done
priority: p3
size: s
depends:
branch: t3/w12-tests-on-base
---

## Why

Open Follow-ups of done tasks 0316 and 0322 (second-family review nits). Each is a missing row;
one item is a test-only type cleanup.

## Done when

- [x] 0316: a row shows that `Opts::for_session` (`crates/lw-core/src/analyze/opts.rs`) takes
      `debounce_ticks` from the session `meta.config.classify`; it fails if the line is dropped.
- [x] 0322: a tick-loop row where the verdict stays and `one_path` changes: the caveat follows,
      with no verdict-change event.
- [x] 0322: the web one-path caveat test (`crates/lw-web/src/api/tests/report.rs`) also asserts
      the `/api/status` verdict.
- [x] 0322: the `OverrunHold` tests in `crates/lw-run/src/tick/overrun.rs` use `LiveVerdict`, not
      `(Verdict, bool)` tuples, if the hold API takes `LiveVerdict`; else record why the pair stays.
- [x] No golden change; no assert removed.
- [x] Arch review 7 f9: a `classify/tests.rs` row: a late tick does not enter the loss window (now only in `lw-run` stall_tests).
- [x] Arch review 7 f4: `docs/ANALYSIS-MAP.md` D1-D13 cite functions, not line numbers (many are stale after 0341); D1 says one function.

## How to check

`TARGET_VOLUME=lw-target-0353 sh scripts/verify-changed.sh`.

## Result

- The `OverrunHold` pair item needed no code change. The hold API takes `LiveVerdict` since task
  0341 (8acf153), and the hold tests (`overrun_tests.rs` since task 0343) use `LiveVerdict`. No
  `(Verdict, bool)` pair of verdict and one-path fact goes into the hold.
- Each new row passes on the unchanged code and fails with the mutation (CI host):

| Row | Mutation | Failure output |
|---|---|---|
| `the_report_takes_the_debounce_of_the_session_settings` | `opts.rs`: drop `debounce_ticks: c.debounce_ticks,` | left `[InternetProblem]`, right `[SinglePath]` |
| `a_one_path_change_under_the_same_verdict_...` (no event) | `verdict_track.rs`: `(v.verdict != self.live.verdict)` -> `(v != self.live)` | `tick 3`: left `(LineProblem, true, true)`, right `(LineProblem, true, false)` |
| same row (caveat follows) | `verdict_track.rs`: `self.live = v;` -> `if change.is_some() { self.live = v; }` | `late tick after 3`: left `(LineProblem, false, false)`, right `(LineProblem, true, false)` |
| `/api/status` verdict assert | `api/live.rs`: `verdict: snap.verdict.map(\|l\| l.verdict),` -> `verdict: None,` | left `Null`, right `"line_problem"` |
| `a_late_tick_does_not_enter_the_loss_window` (lost target) | `loss_window.rs`: drop `if t.late { return; }` | `a lost target on a late tick`: left `Degraded`, right `Ok` |
| same row (no tick pushed out) | `loss_window.rs`: late tick enters, not counted | `late ticks without loss`: left `Degraded`, right `Ok` |

## Follow-ups

- `docs/ANALYSIS-MAP.md` outside D1-D13 is stale too (the brief limited the edit): the rows
  "Suspend gap" and "Clock jump" say that the live limit is the literal 2.0 s (it is
  `CLOCK_STEP_S`), and section 4 cites `lw-run/src/tick/overrun.rs:decide` (now
  `lw-run/src/tick/outage_alert.rs:decide`).
- `cargo test -p lw-web --lib` alone does not compile without `--features ts`
  (`api/tests/ts_bindings.rs` has no feature gate). Full CI is not affected.

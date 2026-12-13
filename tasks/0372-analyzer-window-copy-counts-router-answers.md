---
id: 0372
title: "The analyzer's own-traffic window copy follows the classifier's router-answer rule"
status: done
priority: p2
size: s
depends: 0358
branch: t3/w8-analyze
---

## Why

Review 0358 Opus r3 (2026-12-07). The analyzer's copy of the classifier loss window (`step_loss_window`,
`crates/lw-core/src/analyze/ingest/record.rs`) counts router loss when the router answered once in the
run (`gw_seen`). The classifier counts it only when a counted tick in the current window answered
(`gw_answers`). A run lasts days, so one early answer is enough.

- f1: gw answers on ticks 0..9 then never; idle net loss 2/3 every 5th tick on 100..400; a lossless heavy
  tick every 25 s. Classifier: about 300 Degraded ticks. Analyzer: 0; `f_degraded` hidden.
- f2: before the first answer of a run, a heavy gw-fail tick can make the window Degraded and the
  analyzer counts it as network time (at most 30 ticks, once per run). ANALYSIS-MAP D5 "never less" is false.
- f3: no row has a heavy tick that loses a router probe after the router answered.

## Done when

- [x] The analyzer copy uses the classifier's own answer count per window (no copied rule).
- [x] A row with the f1 input finds `f_degraded`; it fails on the base commit (field `RED:`).
- [x] A row with a heavy router-loss tick after an answer; `window_loss = net loss only` fails it.
      Row "r3 f3: router loss on heavy bursts" is in; the mutant run was not done (the worker's
      permission rules blocked a commit off the branch). By count: the mutant drops only the merge
      gap (101..106), so 23 Degraded ticks per burst stay and `degraded_ticks == 0` fails.
      Evidence (2026-12-13): the row exists (crates/lw-session/src/tests/own_traffic.rs:140); the mutant run is not done: moved to task 0516 (C1).
- [x] D5 and the code comment state the f2 case as it is, or the fix removes it.

- [x] Arch review 10 f2, first commit: `Ingest::sample` (`analyze/ingest.rs:170`, 75 of 80 lines) loses the link step and the quality step to own functions.
- [x] Arch review 10 f1: one `classify::LossWindow` type holds the late, window-size, counted and per-window router-answer rules; `PathClassifier` and the analyzer both drive it; `step_loss_window` is deleted.
- [x] Arch review 10 f11: `ingest.rs` uses `classify::discounted` where it writes `own.any() || host_late` by hand.

## How to check

`ak check fast`; full CI; local golden check (no golden change, or each entry explained).

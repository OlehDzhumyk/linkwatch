---
id: 0378
title: "The analyzer loss window works when a session has no run id"
status: done
priority: p3
size: s
depends: 0372
branch: t3/w9-ingest
---

## Why

Review w8-analyze r1 f1 (Opus and neon, 2026-12-07): `OwnLoadAcc::scan_tail_run` starts as `""`
and `LossWindow::default()` has size 0 (`analyze/accs.rs`). `own_activity`
(`analyze/ingest/record.rs`) makes a real window only when the run id changes. A session with
`"run":""` keeps size 0, so heavy own-traffic loss is counted as network time (69 Degraded ticks
for 3 lossy heavy bursts; base gave 0). No writer makes an empty run id now: the case is latent.
Neon Q9: the arch review 10 f1 box in 0372 is ticked, but the 2-line `step_loss_window` wrapper
stays (`record.rs`, `docs/ANALYSIS-MAP.md` D5).

## Done when

- [x] `scan_tail_run` is `Option<String>` (or the window is sized at first use); a row with
      `run == ""` and 3 lossy heavy bursts gives 0 Degraded ticks, the same as a named run.
- [x] `step_loss_window` is deleted; D5 names `LossWindow` only.

## Hard cases

| Case | Row in `lw-session/src/tests/own_traffic.rs` (`a_run_without_an_id_...`) |
|---|---|
| `""` run first, then a named run | "no run id first, then a named run": 0 Degraded ticks |
| A named run, then `""` | "a named run first, then no run id": 0 Degraded ticks |
| Window size is `classify.window_ticks` in both | "window size ..." rows: the same count as the named run, not zero |

## How to check

`ak check fast`; full CI; local golden check (analysis rule).

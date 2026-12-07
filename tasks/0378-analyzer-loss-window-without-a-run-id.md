---
id: 0378
title: "The analyzer loss window works when a session has no run id"
status: todo
priority: p3
size: s
depends: 0372
branch:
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

- [ ] `scan_tail_run` is `Option<String>` (or the window is sized at first use); a row with
      `run == ""` and 3 lossy heavy bursts gives 0 Degraded ticks, the same as a named run.
- [ ] `step_loss_window` is deleted; D5 names `LossWindow` only.

## How to check

`ak check fast`; full CI; local golden check (analysis rule).

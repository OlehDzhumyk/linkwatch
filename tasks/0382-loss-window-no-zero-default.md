---
id: 0382
title: "LossWindow has no zero-size default; band_of returns the frequency; no test-only import shim"
status: blocked
priority: p1
size: xs
depends:
branch: t3/w11-0382-on-base
---

## Why

Arch review 11 (2026-12-07), subtraction:
- S3 / f3 should CONFIRMED (latent, fails open): `crates/lw-core/src/classify/loss_window.rs:102`
  derives `Default`, a window of size 0. It never holds a tick, so `holds_own_loss` is false and an
  own-traffic tick counts as network loss. Safe today only because `own_activity`
  (`analyze/ingest/record.rs:62-67`) replaces it first; no type keeps that order. Before the v0.14.0 tag.
- S4 / f12 nit: `analyze/ingest.rs:421` computes `s.freq_mhz.or(a.radio.last_freq_mhz)` again after
  `band_of`; `band_of` returns the frequency too.
- S5 / f9 nit: `classify.rs:5-6` `#[cfg(test)] use crate::model::Verdict;`; `classify/tests.rs` imports it.

## Done when

- [ ] `LossWindow` has no `Default`; it is built with `new(window_ticks)` or held as `Option<(run, LossWindow)>`.
- [x] S4 and S5 deleted.

## How to check

`ak check fast`; full CI; local golden check (no golden change).

## Follow-ups

- Blocked, box 1: the field `loss_window` is in `OwnLoadAcc`
  (`crates/lw-core/src/analyze/accs.rs`), which derives `Default`. That file was not in the brief's
  owned files. Plan: hold the run in one `Option` there (run id, `ScanTail`, `LossWindow`), set it
  in `own_activity`, and remove `Default` from `LossWindow`.

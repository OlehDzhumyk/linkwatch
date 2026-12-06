---
id: 0324
title: "A no-link span keeps its last carrier across a new run (false one-path layer)"
status: done
priority: p1
size: xs
depends:
branch: t3/task-0324
---

## Why

Second-family review of 0316 F3 (`.git/handover/0316-f3-review.md`, should, CONFIRMED,
pre-existing): `analyze/ingest.rs` merges a no-link span (`a.link.no_link`) across a new run within
`merge_gap_s` and overwrites its `last_carrier` with `None` (the new run has no carrier yet).
`stages/cross_path.rs` `link_lost_paths` then drops the cable as a witness of the outage: a
`RouterProblem` becomes `SinglePath`, or a Wi-Fi alone with `WanDown` and router answers names
`InternetProblem` while the cable lost link with it (the live loop says `SinglePath`).

Example: `wlo1` and `eth0` with carrier in run r1 (0..100 s); 100..105 the router fails (`wlo1`
`WanDown`, `eth0` loses carrier: span (100, 105, Some(99))); restart at 105; r2 at 106: `eth0` no
carrier, span becomes (100, 107, None).

## Done when

- [x] A merge into an existing span never replaces a known `last_carrier` with `None` (or a new
      run starts a new span); a test with the example fails on master.
- [x] No golden change, or each entry explained (Golden-change trailer).

## How to check

`sh scripts/verify-changed.sh`; verdict logic: second-family review.

## Review (second family, gemini-4-neon, 2026-12-06)

Round 1: unsafe, must CONFIRMED: after a clock step back across a restart, the new span came
after a later one, and `windows::overlapping` (binary search, sorted spans) found the carrier of
the old run for an episode of the new run (false `RouterProblem`). Fixed: a new run after a step
back keeps the old span (its carrier becomes the new run's, as before 0324); a new run within the
gap starts where the last span ended (no hole that `coverage` bridges, no overlap after a restart
within one tick). Tests added for an episode of the new run 9 s after the carrier loss, a long
unplug across a restart, and the step back (it fails on the first fix).

Round 2: safe, confidence high. Should applied: a test for a new run within the gap (it fails
when the new span starts at its own tick). Nit applied: after a step back, a tick before the last
span changes nothing.

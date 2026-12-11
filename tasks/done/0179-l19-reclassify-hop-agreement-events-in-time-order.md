---
id: 0179
title: L19: --reclassify gives the live answer when discovery changes the hop (review 2)
status: done
priority: p1
size: m
depends: 
branch: t3/reclassify-hop-events-time-order
---

## Why

Opus review 2026-12-02 (bc05c78..fc215dc), Must fix, CONFIRMED. The claim in
`crates/lw-core/src/analyze/hop.rs:12-14` and `stages/cross_path.rs:440-447` that
`demote_unseen_hop` makes `--reclassify` give the same report as the live loop is false.
Failing input: one run, paths wlo1 and eth0. Hop A answers at ticks 0..79 and fails from tick 80.
The internet also fails from tick 80 to 399 on both paths. At 99.5 s discovery writes
`isp hop B (was Some(A))`; B answered discovery's echo once and then fails every tick. The loader
reads events after samples. Live: ticks 80..99 `isp_down` (20), ticks 100..399 `wan_down` (300),
dominant `wan_down` (`isp_down` is 6%, below `NEAR_STATE_SHARE` 0.25). `--reclassify`: no reset is
seen, so all 320 ticks are `isp_down`; `demote_unseen_hop` looks only at `ep.start` (80, where A is
known) and changes nothing: the report says `isp_down` and `line_problem`. Plain analyze says
`wan_down`.

## What

1. Make the session loader (`session` is the only loader) merge events into the sample stream by
   time, so `Reclassifier` sees the note on time. Keep `demote_unseen_hop` only for old recordings
   (state in the report when it is still needed).
2. Add the input above to the agreement test (`src/run/tick/hop.rs`, the test of 0163; today it
   covers only an outage that starts after the note). It must fail on the old code.
3. Should fix, PLAUSIBLE, same area: the demotion decides by episode start, the live loop decides
   per tick. Input: an outage starts at tick 100 while B is unknown, B answers at 150 and then
   fails until 399: live gives 50 `wan_down` and 249 `isp_down` ticks (dominant `isp_down`,
   `line_problem`); the report demotes to `wan_down` and `upstream_problem`. Apply
   `without_unseen_hop` per bad tick at report time if that gives the live answer; write the
   input as a test first; if it does not fail, say so and close the item.
4. `src/run/tick/hop.rs:218-221`: the test returns early (a pass) when the host has no routed
   interface, so it cannot fail there. Make it fail, or `#[ignore]` with a reason.
Model: Opus. Kind: behaviour change; golden diff explained per entry (`Golden-change:` trailer).
A new field in a stored format needs the owner's yes (not needed here: only the load order).

## Done when

- [x] The input of item 1 gives the same verdict live, in plain analyze and in `--reclassify` (test fails on the old code, shown).
- [x] Item 3 has a test row, fixed or closed with a reason. Item 4 done.
- [x] Golden diff, if any, explained per entry. Full CI passes, also `--no-default-features`.
  No golden diff. CI: every gate passes (FULL=1) except cargo-deny advisories: `pin-project-lite
  0.2.18` in `Cargo.lock` was yanked upstream (lock file not changed here; needs `cargo update -p
  pin-project-lite` by the owner of `Cargo.lock`).

## How to check

`TARGET_VOLUME=lw-target-0179 scripts/ci.sh --docker` passes.
Files you own: `crates/lw-core/src/analyze/**`, `crates/lw-core/tests/**`, `src/session/**`, `src/run/tick/hop.rs`, `testdata/golden/**` (explained), `CHANGELOG.md`, `tasks/done/0179-*.md`.

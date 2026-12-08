---
id: 0391
title: compare reconcile moves episodes only (no dead incidents move)
status: done
priority: p3
size: xs
depends:
branch: t3/w15-0391
---

## Why

Arch review 13 f6 / S2: `crates/lw-core/src/compare/one_path.rs:56-59` `reconcile` still moves
`report.incidents`; no non-test reader of the field was found. Kind: refactor (subtraction). Model: Sonnet.

## Done when

- [x] Confirm no reader (support pack, Markdown, web API) prints the reconciled `incidents` map; name the grep.
- [x] Delete the move and its asserts in `compare_tests.rs`; no golden change.

## How to check

`ak check fast`; full CI.

## Result

The only non-test caller of `reconcile` is `lw-support-report/src/lib.rs:58`
(`grep -rnE '\breconcile\(' crates src --include='*.rs'`). No code after it reads the map.

Greps (test files left out):

- `grep -rnE '\.incidents\b' crates src --include='*.rs'`:
  - `analyze/detect.rs:407,409` (`f_incidents` text): reads the map, but only in the analyze stage
    (`stages/summary.rs:77`), before `reconcile`. The pack copies the finished message.
  - `pack_rules/{faults,asks}.rs` `f.incidents`: `LayerIncidents`, built from the episodes
    (`lw-support-report/src/facts.rs:124`, `pack_rules/layers.rs:25`).
  - `lw-support-report/src/{render.rs,render/tables.rs}` `pack.incidents`, `h.incidents`: the pack
    rows and the heading, not the report map. The rows come from the episodes (`incident_rows.rs:32`).
- `grep -rnE 'f\.incidents|\bof\(Verdict::' crates/lw-core/src/pack_rules`: `asks.rs:93,99,110`,
  `faults.rs:42-56`, `layers.rs:46`; all `LayerIncidents`.
- `grep -rnE '\.incidents\b' crates/lw-web/src`: no hit.
- Same grep on `compare.rs` and `compare/`: no code hit; the findings are made before `reconcile`.
- `grep -rnE '\.incidents\b' src/web/ui/src`: only the string key `report.incidents`.
- The pack headline sums the other counts, not the map (`lw-support-report/src/lib.rs:134-144`).
  Neither the pack nor the pack rules serialize a `Report`.

## Follow-ups

Two comments still say that the correction moves the report counts. Both files were outside this task:

- `crates/lw-core/src/pack_rules/layers.rs:9-10`.
- `crates/lw-support-report/src/tests/ask_words.rs:195-196`.

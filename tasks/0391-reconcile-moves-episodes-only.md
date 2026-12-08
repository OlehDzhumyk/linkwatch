---
id: 0391
title: compare reconcile moves episodes only (no dead incidents move)
status: doing
priority: p3
size: xs
depends:
branch: t3/w15-0391
---

## Why

Arch review 13 f6 / S2: `crates/lw-core/src/compare/one_path.rs:56-59` `reconcile` still moves
`report.incidents`; no non-test reader of the field was found. Kind: refactor (subtraction). Model: Sonnet.

## Done when

- [ ] Confirm no reader (support pack, Markdown, web API) prints the reconciled `incidents` map; name the grep.
- [ ] Delete the move and its asserts in `compare_tests.rs`; no golden change.

## How to check

`ak check fast`; full CI.

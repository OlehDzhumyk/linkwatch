---
id: 0139
title: Z1: pay the size debt that the rustfmt pass made
status: done
priority: p1
size: s
depends: 
branch: t3/size-debt-after-rustfmt
---

## Why

The rustfmt pass made lines longer in count. Three files went over 500 lines
(`analyze/mod.rs` 505, `analyze/attribution.rs` 589, `support_report/i18n.rs` 538) and four
functions went over 80 lines (`attribute_core` 212, `candidates` 87, `explain_with` 93,
`Config::validate` 95). This is a pure refactor: no golden change, no behaviour change, no test removed.

## Done when

- [x] `analyze/mod.rs`, `analyze/attribution.rs` and `support_report/i18n.rs` are at most 500 lines.
- [x] `attribute_core`, `candidates`, `explain_with` and `Config::validate` are at most 80 lines.
- [x] The evaluation order in `attribute_core` is unchanged (golden snapshots and attribution tests pass).
- [x] No golden file changes. No test is removed.
- [x] `tools/size-baseline.json` shrank through `tools/size-ratchet.py update`; the seven entries are gone.
- [x] `TARGET_VOLUME=lw-target-z1 scripts/ci.sh --docker` passes.

## How to check

`TARGET_VOLUME=lw-target-z1 scripts/ci.sh --docker` passes. `git diff master -- testdata` is empty.

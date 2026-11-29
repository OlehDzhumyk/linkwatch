---
id: 0139
title: Z1: pay the size debt that the rustfmt pass made
status: doing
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

- [ ] `analyze/mod.rs`, `analyze/attribution.rs` and `support_report/i18n.rs` are at most 500 lines.
- [ ] `attribute_core`, `candidates`, `explain_with` and `Config::validate` are at most 80 lines.
- [ ] The evaluation order in `attribute_core` is unchanged (golden snapshots and attribution tests pass).
- [ ] No golden file changes. No test is removed.
- [ ] `tools/size-baseline.json` shrank through `tools/size-ratchet.py update`; the seven entries are gone.
- [ ] `TARGET_VOLUME=lw-target-z1 scripts/ci.sh --docker` passes.

## How to check

`TARGET_VOLUME=lw-target-z1 scripts/ci.sh --docker` passes. `git diff master -- testdata` is empty.

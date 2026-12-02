---
id: 0165
title: D2: narrow needless pub items in lw-core and lw-sense (review subtraction)
status: done
priority: p2
size: s
depends: 
branch: t3/narrow-pub-items-unreachable-pub
---

## Why

Opus review 2026-12-02, subtraction, CONFIRMED by grep: nothing outside lw-core uses
`classify.rs:18,50,203` (`instant_state`, `without_unseen_hop`, `lacks_link`), `compare.rs:37`
(`match_networks`), `verdict/mod.rs:182` (`explain_with`). In a lib crate `pub` turns off the
dead-code warning, so unused items stay. Make them `pub(crate)` or delete them if unused. Turn on
the `unreachable_pub` lint in `lw-core` and `lw-sense` only if it needs no `allow`; the freeze
(until 2026-12-16) covers workflow mechanisms, not code lints, but list the lint in the report.
Model: Sonnet. Kind: refactor (no golden change).

## Done when

- [x] Each item above is `pub(crate)` or deleted; whatever `unreachable_pub` then reports in the two crates is handled the same way.
- [x] `cargo clippy -D warnings` passes with default and `--no-default-features`. No `allow` added. Full CI passes.

## How to check

`TARGET_VOLUME=lw-target-0165 scripts/ci.sh --docker` passes.

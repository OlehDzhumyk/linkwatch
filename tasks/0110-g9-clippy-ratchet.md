---
id: 0110
title: G9: clippy ratchet (deny lints, then per-file baseline)
status: doing
priority: p2
size: m
depends: 
branch: t3/clippy-ratchet-gate
---

## Why

Debug leftovers and unchecked `unwrap` or casts cause field defects. The ratchet stops new ones and lets old ones shrink.

## Done when

- [ ] `dbg_macro`, `todo`, `unimplemented` and `allow_attributes_without_reason` are denied.
- [ ] `unwrap_used`, `expect_used` and cast lints run with a per-file baseline that can only shrink.
- [ ] CI enforces both.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. A new `unwrap()` in a scratch branch fails the ratchet.

---
id: 0349
title: "Pack rules (wifi_only_fault, load_only_fault, readiness, ruled-out) move from build_pack to core"
status: doing
priority: p2
size: m
depends: 0341
branch: t3/task-0348-on-base
---

## Why

Architecture review 6 (2026-12-07) f5. ADR 0001: rules live in the pure core; surfaces format.
`build_pack` (crate `lw-support-report`) decides `wifi_only_fault`,
`load_only_fault`, the readiness level and the "already ruled out" list itself. Another surface
that needs the same answer must copy the rule. 0341 splits the long functions first.

## Done when

- [ ] The four decisions are functions in `lw-core` (or `lw-model` when they need no analysis),
      over typed inputs; `build_pack` only formats their results.
- [ ] Each rule has a table test at the core layer; the pack tests stay green with no assert removed.
- [ ] No golden change; no support pack text change.

- [ ] `has_wired`/`has_wifi` leave `FaultRules`: they are facts (methods on `PackFacts`), not rules (0341 r1 f4).
- [ ] Arch review 7 f6: `FaultRules`, `readiness`, `readiness_level` and `ruled_out` leave `lw-support-report/src/lib.rs` (489 lines).
- [ ] Arch review 7 f11: the Why line points to `build_pack` by name, not `lib.rs:201`.

## How to check

`TARGET_VOLUME=lw-target-0349 sh scripts/verify-changed.sh`, then full CI.

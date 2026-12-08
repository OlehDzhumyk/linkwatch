---
id: 0392
title: One tick-paths function for the loop and the test harnesses; retire the frozen base step
status: todo
priority: p3
size: s
depends: 0371
branch: t3/w21-0392
---

## Why

Arch review 13 f4 / S3 and f3 / S1. The per-tick body of `Paths::record` (`tick/paths.rs:57-67`) has three
test copies (`stall_tests.rs:162-172`, `stall_oracle/head.rs:82-93`, `summary/tests.rs:80-87`;
`summary/tests.rs:86` builds `VerdictPath` by hand). After 0371 the frozen base step
(`stall_oracle/base_step.rs`, `base_hold.rs`) has no live twin and will drift. Kind: refactor. Model: Sonnet.

## Done when

- [ ] One function in `tick` (classify, `note_link`, `take_part`) that the loop and every harness call.
- [ ] base_step/base_hold deleted or replaced by recorded expectations (per 0371 result); oracle keeps P1-P4.
- [ ] Review 0394 r1 f1 (nit): assert first_urgent(base) == None for named row C22 (stall_oracle/named.rs:92), or drop the claim in its comment.

## How to check

`ak check fast`; full CI; stall_oracle sweeps unchanged.

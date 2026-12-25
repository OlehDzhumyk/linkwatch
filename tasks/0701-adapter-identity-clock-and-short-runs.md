---
id: 0701
title: "Adapter identity: a clock in the past, a stop during a look, and the antenna count in repeats"
status: todo
priority: p2
size: s
depends: 0698
branch:
---

## Why

Findings r1 to r7 of `reviews/2026-12-22-0698-claude-opus-5-6-r1.md` (f1 to f7 there). This task must be closed before the first analysis asks `SessionMeta::adapter_at`. The stored values and their order are right today.

## Done when

- [ ] f1: `adapter_at` gives the adapter of the right run when a later run started with a clock in the past. A test has run 1 on 20 December, run 2 with `since` on 1 December and a question for 20 December. CONTRACTS names the rule.
- [ ] f2: a stop during the second or third antenna question does not lose the entry that waits, and the stop does not wait. A test covers the last step of `follow`.
- [ ] f3: an antenna count that only one of two entries has does not make them different for the limit; the entry with the count stays.
- [ ] f4 to f7: CONTRACTS and the comments name the limits: one thread for each hung path and session, no save after a crash on a full disk, no limit for all paths together, other failed reads are not asked again in the run.
- [ ] From 0702 (reviews/2026-12-22-0641-claude-opus-5-6-r1.md): f1: the evidence bundle has `host_ms` for `gw`, `isp`, `net` and `tcp` when the session has it. A test row has a value in each. This must be closed before 0644.
- [ ] From 0702, f2: the table of `echo_tests.rs` has a reply stamp that is later than the read, with no clock step; the result is no field. Red with `unwrap_or_default`.
- [ ] From 0702, f3 to f6: the reason of the 1 ms limit is right (a slew turns both clocks at the same rate); correct each nit that costs one line, and say why the others stay.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

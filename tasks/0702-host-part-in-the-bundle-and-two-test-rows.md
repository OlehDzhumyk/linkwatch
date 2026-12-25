---
id: 0702
title: "host_ms: the same rule for each probe in the evidence bundle, and the missing test row"
status: dropped
priority: p2
size: s
depends: 0641
branch:
---

## Why

Findings f1 to f6 of `reviews/2026-12-22-0641-claude-opus-5-6-r1.md`. The bundle keeps `host_ms` for `net` and drops it for `gw` and `isp`, so a reader takes "dropped" for "not measured". This must be closed before task 0644 reads the field.

## Done when

- [ ] f1: the bundle has `host_ms` for `gw`, `isp`, `net` and `tcp` when the session has it. A test row has a value in each of them.
- [ ] f2: the table of `echo_tests.rs` has a reply stamp that is later than the read, with no clock step; the result is no field. The row is red with `unwrap_or_default`.
- [ ] f3: the comment of the 1 ms limit and the name of its row give the right reason: a slew turns both clocks at the same rate.
- [ ] f4 to f6: read the three nits; correct each one that costs one line, and say why the others stay.

## How to check

Tests, each red without the change; the checks of AGENTS.md "Verifying". No golden file changes.

## Dropped

2026-12-25: moved to 0701

---
id: 0100
title: G0: faster CI (no --release tests, one clippy run, nextest)
status: doing
priority: p0
size: s
depends: 
branch: 
---

## Why

CI is slow. Tests run with `--release`, clippy runs more than once, and the test runner is the default one.

## Done when

- [ ] Tests run without `--release`.
- [ ] Clippy runs once and its output feeds the size ratchet.
- [ ] Tests run with `cargo nextest`.
- [ ] Full CI time is lower than before; the new time is in the commit message.

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes. Compare the run time with the old one.

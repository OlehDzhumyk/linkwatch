---
id: 0149
title: G14: local CI builds the crate twice for the no-feature tests (review of f7b6fa5..90983be)
status: done
priority: p2
size: xs
depends: 
branch:
---

## Why

The owner wants quality and speed. `scripts/ci.sh` runs the test suite three times (default,
`TZ=Pacific/Chatham`, `--no-default-features`) and clippy twice. The `--no-default-features`
test run needs a second full debug build of every test binary, which is most of the local wall
time and memory; the core tests already run in the default build. The clippy run without
features already catches a feature that the core needs (it type-checks every target).

The permit test `the_build_permit_stays_with_the_analysis_when_the_handler_is_dropped`
(`src/web/api/tests/report.rs`) polls in an unbounded `while` loop. If the handler waits on
something other than the permit, the test hangs until the runner timeout instead of failing.

Files: `scripts/ci.sh`, `.github/workflows/ci.yml` (comment only, if needed),
`docs/adr/0008-deterministic-gates.md`, `src/web/api/tests/report.rs`.

## Done when

- [x] Local `ci.sh` keeps `cargo clippy --all-targets --no-default-features` and drops the
      `--no-default-features` test run (GitHub CI keeps it), or runs it only with `FULL=1`.
      ADR 0008 says which gate runs where.
- [x] The permit test loop has a bound (a count or a timeout) and fails with a message when the
      permit is never taken.
- [x] The time of a warm `scripts/ci.sh --docker` run before and after is in the commit message.

Coordinator, df6505d: warm `scripts/ci.sh --docker` on master took 21 s after the change (no source change since the last build).

## How to check

`TARGET_VOLUME=lw-target-<task> scripts/ci.sh --docker` passes.

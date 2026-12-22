---
id: 0616
title: Tests of lw-run that run a session do not share the mark desk
status: doing
priority: p2
size: s
depends: 0607
branch: t3/task-0616
---

## Why

`cargo test -p lw-run --lib close_bundles` fails in local Docker. `mark_intake::desk` is one static of the process. CI uses nextest (one process per test) and is green. `scripts/verify-changed.sh` uses `cargo test` (threads), so a mark of one test goes to the session of another.

## Done when

- [ ] Each test that runs a session holds one shared async lock (`crates/lw-run/src/tests/desk_lock.rs`) for the whole test. The product code does not change.
- [ ] `cargo test --locked -p lw-run --lib close_bundles` passes 50 times of 50 on the CI host. The same command on the base fails.
- [ ] The full `cargo test --locked -p lw-run --lib` passes 5 times of 5.
- [ ] A test that fails does not make the others fail.

## How to check

Rejects: a repeated run has a failure, or a longer wait or a retry hides the fault.
Model: Opus.

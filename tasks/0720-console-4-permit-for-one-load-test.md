---
id: 0720
title: "Console 4: a permit for one load test, and the notice to the other meters"
status: todo
priority: p3
size: m
depends: 0719, 0708, 0710
branch:
---

## Why

The console approves a load test (owner, 2026-12-22). No test needs a typed code. The limits stay in the meters.
No work before the owner accepts the draft and ends the pause.
Specification: sections 5, 5.1, 6 and the tables T and G of section 11 of [docs/design/console-and-meters.md](../docs/design/console-and-meters.md).

## Done when

- [ ] The order of section 5: both free, receiver ready, runner connects, both prove S, load, both store the result. The console reads the result with the `id`.
- [ ] The window is in the session of **both** devices before the first byte. Test: the store of one side fails, and 0 data bytes flow.
- [ ] Rows T1 to T10 and G2 to G5 as tests on loopback. T10 has a meter with a clock that is wrong by one day.
- [ ] The meter checks each limit itself. Test: a console that asks for 600 s, 50 GB, the gateway as `peer` and a seventh test in one hour gets a refusal, or the smaller own limit. All checks are red when they live only in the console.
- [ ] A key without the right `load` gets 403 for a permit and for a notice.
- [ ] The meter of the console device goes through the same function as a remote one (one function, no second set of rules).
- [ ] Blocked port: the roles change one time, with a new S. A second failure gives "Not measured" and stores no outage. The next test starts with the roles that worked.
- [ ] `load-test stop` on either device stops both within 2 s. A stop from the console does the same.
- [ ] The notice: a third meter stores `load_test` with the role `nearby` for at most 75 s. It can only take blame away. It counts for the limit of 6 per hour. So does a permit whose test sent no byte (test: seven empty permits, the seventh is refused). A meter that does not answer the notice does not stop the test.
- [ ] The load runs on its own thread with its own runtime. Test: a data connection that is always ready does not delay the loop of the ticks.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI layout.

## How to check

Each check is a test that is red without the change; full CI on the CI host. No real network. Late ticks on real devices: 0713.

Files you own: `crates/lw-run/src/meters/**`, new `crates/lw-run/src/load_run.rs`, `crates/lw-run/src/load_intake.rs`, `crates/lw-web/src/link_routes.rs`, `crates/lw-meters/**`, `docs/LIMITS.md`, `CHANGELOG.md`, `tasks/0720-*.md`

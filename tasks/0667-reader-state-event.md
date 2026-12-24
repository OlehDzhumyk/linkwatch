---
id: 0667
title: "The session says what was not read (event reader_state)"
status: done
priority: p1
size: m
depends: 
branch: t3/task-0667
---

## Why

A failed router poll, STUN request or Wi-Fi read leaves only a log line. Later nobody can see if a value was missing or was not read.
Specification: [docs/design/lan-and-web-collection.md](../docs/design/lan-and-web-collection.md), sections 1 and 1.1, rows A9 to A12, F1 and F2.

## Done when

- [x] Event `reader_state` with the names, states, reasons and the bound of section 1.1. An unknown state reads as `other`.
- [x] Readers in this task: router UPnP poll, STUN, Wi-Fi station, survey and scan, DNS servers that are left out (two counts).
- [x] `failed` starts at the third failed read in sequence. One event says that the reader works again.
- [x] `RouterSample` has the raw totals and the mark of a counter reset (F1). `HostSample` has the clock offset and the largest error (F2). All are optional.
- [x] The guest view and the evidence bundle do not have the raw totals. One test for each.
- [x] An old session has no `reader_state`: a test shows that a reader takes this as "not read".
- [x] Collect only: no finding, no verdict, no web UI work. No golden file changes.
- [x] The brief has the context list of `docs/process/coordinator.md`; the row of this task in section 5 of the specification is the start.
- [x] F2: the clock offset does not come from `adjtimex`: the systemd unit blocks it. Use the chrony reply or D-Bus `timesync1` (docs/design/collection-inventory.md), section 3.0.
- [x] A guest sees no new address, name or raw total (test).

## How to check

The tests, each red without the change; full CI on the CI host. `--no-default-features` still passes. Bindings are generated.

Files you own: new `crates/lw-model/src/model/reader_state.rs`, `crates/lw-model/src/model/observer_samples.rs`, new `crates/lw-run/src/reader_state.rs`, `crates/lw-run/src/{observer,public_addr_task,wifi_tasks}.rs`, `crates/lw-sense/src/resolvers.rs`, `crates/lw-sense/src/{host,host/clock}.rs`, `crates/lw-router/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs` (one event kind), `crates/lw-store/src/evidence/redact.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view.rs`, `crates/lw-web/src/api/guest_view/**`, `crates/lw-web/src/api/tests/guest_view.rs`, `testdata/compat/session-fields.txt`, `crates/lw-store/src/evidence/redact_tests.rs`, `testdata/compat/api-fields.txt`, `docs/CONTRACTS.md`, `docs/LIMITS.md`, `src/web/ui/src/api/**` (generated), `CHANGELOG.md`, `tasks/0667-*.md`

---
id: 0760
title: "One lock for the traffic that linkwatch makes itself"
status: todo
priority: p1
size: m
depends:
branch:
---

## Why

Source: [docs/design/feature-map.md](../docs/design/feature-map.md), K5. Today one flag names the interface of the internet speed test (`crates/lw-run/src/speedtest_flag.rs`). It lives in the memory of the service.
The DNS tests, the HTTP probe, the sweep and the load test come next. Without one lock they disturb each other, and a session blames the network for our own load.

## Done when

- [ ] One owner of heavy traffic: kind, path, end time. The order of the table under K5 is its rule, in one pure function with a table test.
- [ ] The internet speed test and its present readers use it. Their behaviour does not change; no golden file changes.
- [ ] A tick never waits. A lower row waits or is skipped, and the count of skips is stored.
- [ ] An owner that ends early or fails frees the lock. Test: a task that is dropped in the middle.
- [ ] `calibrate` and `check --deep` are other processes. They ask the running service, or say "a test runs" and do not start. Test: service not running, service busy, service does not answer.
- [ ] The brief has the context list of `docs/process/coordinator.md`. No web UI work.
- [ ] (owner 2026-12-26, [docs/design/analysis-concept.md](../docs/design/analysis-concept.md) section 7, P1): each own action that sends traffic or uses the radio is stored as an interval: kind, path, start, end. Kinds: sweep, trace, path MTU, hop search, STUN, UPnP poll, DNS tests, speed test, scan, a `calibrate` request. An action that is cut off by a stop has a start and "end not known".
- [ ] A guest and the provider pack see no address in it (test). The report has the bytes per day.

## How to check

The tests, each red without the change; the checks of AGENTS.md "Verifying".

Files you own: `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/event_kind.rs`, new `crates/lw-model/src/model/own_activity.rs`, `crates/lw-store/src/evidence/redact/**`, `crates/lw-web/src/api/guest_view/**`, `testdata/compat/session-fields.txt`, `src/web/ui/src/api/**` (generated), `crates/lw-run/src/speedtest_flag.rs` and its callers in `crates/lw-run/src/**`, `crates/lw-check/src/**` (only the question to the service), `docs/CONTRACTS.md`, `CHANGELOG.md`, `tasks/0760-*.md`

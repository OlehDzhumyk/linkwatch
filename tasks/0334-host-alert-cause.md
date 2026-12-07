---
id: 0334
title: "Host alert cause: an \"interface gone\" alert is a host cause only near its exact time"
status: doing
priority: p1
size: s
depends: 0305
branch: t3/task-0334
---

## Why

Item S-B of task 0305 (Opus re-check of branch 0286). `crates/lw-sense/src/link.rs` `IfindexWatch`
sends the "interface gone" alert in the first tick without the interface: the alert has an exact
time. `attribution/candidates.rs` still gives it the 5 s window of an index change. Case: a real AP
outage from 100 s, the user pulls a USB dongle at 103 s: `ObserverConfirmed`, and the real fault
leaves the network totals.

The owner approved option a (2026-12-07): a new optional stored field on `HostAlert`, added only.
Old session files read as before.

Model: Opus (observer blame, stored event format). Kind: behaviour change, additive stored field.

## Done when

- [ ] `HostAlertCause` (`gone`, `index_change`) as optional `cause` on `EventKind::HostAlert`
      (`serde(default, skip_serializing_if)`); ts-rs bindings committed. An old line reads as `None`.
- [ ] `IfindexWatch` sets the cause.
- [ ] A `gone` alert is a cause only when its offset from the episode start is at most one tick.
      An index change and an old alert without a cause keep the 5 s window.
- [ ] Table rows: AP outage from 100 s with gone at 103 s is not an observer attribution; gone at
      the episode start is observer as before; an old alert without a cause at 103 s as before.
- [ ] CHANGELOG `Unreleased`; stored-format doc.
- [ ] Owned files: crates/lw-model/src/model/host_alert.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/tests.rs, crates/lw-model/src/lib.rs, crates/lw-sense/src/link.rs, crates/lw-sense/src/host.rs, crates/lw-run/src/tick/links.rs, crates/lw-run/src/observer.rs, crates/lw-core/src/analyze/attribution/**, crates/lw-core/src/analyze/attribution_tests.rs, crates/lw-core/src/analyze/stages/facts.rs, src/web/ui/src/api/**, docs/HOST-ISOLATION-SCENARIOS.md, docs/FAILURE-SCENARIOS.md, CHANGELOG.md, tasks/0334-*.md

## How to check

`TARGET_VOLUME=lw-target-0334 sh scripts/verify-changed.sh`, then
`TARGET_VOLUME=lw-target-0334 scripts/ci.sh --docker`.

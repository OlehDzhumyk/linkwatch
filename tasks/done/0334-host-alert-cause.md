---
id: 0334
title: "Host alert cause: an \"interface gone\" alert is a host cause only near its exact time"
status: done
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

- [x] `HostAlertCause` (`gone`, `index_change`) as optional `cause` on `EventKind::HostAlert`
      (`serde(default, skip_serializing_if)`); ts-rs bindings committed. An old line reads as `None`.
- [x] `IfindexWatch` sets the cause.
- [x] A `gone` alert is a cause only when its offset from the episode start is at most 1.5 ticks (review f1).
      An index change and an old alert without a cause keep the 5 s window.
- [x] Table rows: AP outage from 100 s with gone at 103 s is not an observer attribution; gone at
      the episode start is observer as before; an old alert without a cause at 103 s as before.
- [x] CHANGELOG `Unreleased`; stored-format doc.
- [x] Owned files: crates/lw-model/src/model/host_alert.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/tests.rs, crates/lw-model/src/lib.rs, crates/lw-sense/src/link.rs, crates/lw-sense/src/host.rs, crates/lw-run/src/tick/links.rs, crates/lw-run/src/observer.rs, crates/lw-core/src/analyze/attribution/**, crates/lw-core/src/analyze/attribution_tests.rs, crates/lw-core/src/analyze/stages/facts.rs, src/web/ui/src/api/**, docs/HOST-ISOLATION-SCENARIOS.md, docs/FAILURE-SCENARIOS.md, CHANGELOG.md, tasks/done/0334-*.md

## How to check

`TARGET_VOLUME=lw-target-0334 sh scripts/verify-changed.sh`, then
`TARGET_VOLUME=lw-target-0334 scripts/ci.sh --docker`.

## Decisions

- Review round 1 (f1, lead): the limit of a `gone` alert is 1.5 ticks
  (`DRIVER_GONE_MAX_OFFSET_TICKS`), not 1: the next tick stamps the alert after the timer wake and
  some work (offset about 1.001-1.01 tick). Same margin as `classify::limits::OVERRUN_PERIODS`;
  two ticks stays rejected.
- Risk accepted (owner option a): a USB hang can stop traffic seconds before the netdev is
  removed; such a gone alert more than 1.5 ticks after the outage start now gives Network, not
  observer.

## Result

- `HostAlertCause` (`gone`, `index_change`, `other` for unknown values) in
  `crates/lw-model/src/model/host_alert.rs`; `HostAlertKind` moved there too, so `model.rs`
  is 15 lines shorter (ratchet lowered). `EventKind::host_alert` builds an alert without a cause.
- `IfindexWatch` sets `gone` or `index_change`.
- Rule: `attribution/candidates.rs` with `limits::DRIVER_GONE_MAX_OFFSET_TICKS`; the fact
  `driver_reset_gone` comes from the earliest reset of the interface (`stages/facts.rs`).
- Rows: `attribution_tests.rs` `a_gone_alert_is_a_cause_only_within_one_tick_of_the_start`,
  `tick/links.rs` `a_dongle_pulled_during_a_real_outage_does_not_take_the_blame`. Both fail with
  the rule turned off (ObserverConfirmed instead of Network).
- Not done here (files of other owners): docs/INCIDENT-ATTRIBUTION.md rows for the
  `driver_reset_gone` fact and the one-tick limit; the coordinator adds them.

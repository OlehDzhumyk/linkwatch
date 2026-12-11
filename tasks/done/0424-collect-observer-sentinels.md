---
id: 0424
title: Observer sentinels during the run: uevents, rfkill, power supply, CPU throttle, PCIe bus errors, VPN state
status: done
priority: p1
size: m
depends: 0422
branch: t3/w28-0424
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../../docs/design/EVIDENCE-AND-CANARY.md), inventory H9-H13, gap G9, level `basic`. Owner 2026-12-08: in 1.0.
Adapter re-plug, rfkill, battery mode, CPU throttle, PCIe bus errors and VPN state are seen by
`check` only or not at all. Kernel uevents need no permission. Takes the collection part of 0219
(power source, VPN state); the 0219 core rule (`PowerChange` suspect, masking) moves after 1.0.
Model: Sonnet. Kind: collector. After 0422 (both add host sample fields).

## Done when

- [x] uevents: subsystems `usb` and `net`, actions add, remove, bind, unbind, with driver name only (no serial, no vendor string).
- [x] Every 10 s: rfkill soft and hard per radio; power supply online and status; cpufreq current and max, thermal throttle counters; VPN state (tunnel interface up, default route through a tunnel), collection only. Every 60 s: PCIe bus error counters of the network devices.
- [x] A uevent remove or unbind of the adapter of a monitored interface raises the existing `driver_reset` host alert with cause `gone` (exact time; review r1 f1), and stores the uevent as an evidence fact.
- [x] Test that fails on master: a fake uevent `remove` for the adapter of a monitored interface gives one `driver_reset` alert and one stored fact; a fake `tun0` with the default route gives `vpn_active = true`; a missing rfkill dir gives null.
- [x] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [x] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [x] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [x] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [x] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [x] Owned files: crates/lw-sense/src/sentinels/**, crates/lw-run/src/sentinels_task.rs, crates/lw-model/src/model/sentinels.rs, tasks/done/0424-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host.

## Result

- Uevents: `EventKind::Uevent` on the `events` stream (task `sentinels`, own blocking thread).
- States: new optional fields of `HostCounters` in the 10 s `counters` record.
- State table of the hard cases: `crates/lw-sense/src/sentinels.rs` (module comment).
- One re-plug gives two `driver_reset` alerts: this one (`gone`, kernel time) and the one of the
  tick (`gone` or `index_change`). The analyzer takes the earliest. Its window as a cause is
  1.5 ticks (review r1 f1: without a cause it was 5 s, and a re-plug soon after a network outage
  blamed the host).
- Also changed, not in "Owned files": `crates/lw-run/src/session_run.rs` (one spawn line),
  `crates/lw-store/src/compat_tests.rs`, `testdata/compat/api-fields.txt`, `crates/lw-check/src/host.rs`.
- Cost, release build, CI host (x86_64, kernel 7.3.4, 3 runs). Counters record: 135 to 136 ms CPU
  per hour and 8.57 MB per day (991 bytes per line, not compressed); task 0422 alone had 53 to
  56 ms and 5.63 MB. Idle uevent thread: 321 to 374 ms CPU per hour, 0 bytes without events.
- Method: `cargo test --release -p lw-run _cost -- --ignored --nocapture`. Limits: a container
  (`eth0`, `lo`), no rfkill, no thermal throttle counters, no PCIe card; reads back to back.
- Not recorded: USB runtime power status (design H12; not in "Done when").

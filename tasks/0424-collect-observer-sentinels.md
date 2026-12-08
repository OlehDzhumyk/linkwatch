---
id: 0424
title: Observer sentinels during the run: uevents, rfkill, power supply, CPU throttle, PCIe bus errors, VPN state
status: todo
priority: p1
size: m
depends: 0422
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory H9-H13, gap G9, level `basic`. Owner 2026-12-08: in 1.0.
Adapter re-plug, rfkill, battery mode, CPU throttle, PCIe bus errors and VPN state are seen by
`check` only or not at all. Kernel uevents need no permission. Takes the collection part of 0219
(power source, VPN state); the 0219 core rule (`PowerChange` suspect, masking) moves after 1.0.
Model: Sonnet. Kind: collector. After 0422 (both add host sample fields).

## Done when

- [ ] uevents: subsystems `usb` and `net`, actions add, remove, bind, unbind, with driver name only (no serial, no vendor string).
- [ ] Every 10 s: rfkill soft and hard per radio; power supply online and status; cpufreq current and max, thermal throttle counters; VPN state (tunnel interface up, default route through a tunnel), collection only. Every 60 s: PCIe bus error counters of the network devices.
- [ ] A uevent remove or unbind of the adapter of a monitored interface raises the existing `driver_reset` host alert with no cause value, and stores the uevent as an evidence fact.
- [ ] Test that fails on master: a fake uevent `remove` for the adapter of a monitored interface gives one `driver_reset` alert and one stored fact; a fake `tun0` with the default route gives `vpn_active = true`; a missing rfkill dir gives null.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen".
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No new `Verdict`, cause name or `HostAlertCause` value (owner 2026-12-08). No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Shared files are append-only: add lines, never change or move other lines (design 4.1): `crates/lw-sense/src/lib.rs`, `crates/lw-model/src/model.rs`, `crates/lw-model/src/model/observer_samples.rs`, `crates/lw-run/src/lib.rs`, `crates/lw-config/src/config.rs`, `src/cli/mod.rs`, `crates/lw-core/src/verdict/mod.rs`, `crates/lw-core/src/lib.rs`, `crates/lw-check/src/lib.rs`, `crates/lw-config/src/lib.rs`, `crates/lw-store/src/lib.rs`, `crates/lw-session/src/lib.rs`, `testdata/compat/session-fields.txt`, `CHANGELOG.md`, `src/web/ui/src/api/**`. In `crates/lw-model/src/model.rs` the append points are one `mod`, one `pub use`, and new variants last in `enum EventKind`. Merge order by task id; the later branch rebases and resolves only added lines.
- [ ] Owned files: crates/lw-sense/src/sentinels/**, crates/lw-run/src/sentinels_task.rs, crates/lw-model/src/model/sentinels.rs, tasks/0424-*.md, crates/lw-sense/src/lib.rs, crates/lw-model/src/model.rs, crates/lw-model/src/model/observer_samples.rs, crates/lw-run/src/lib.rs, crates/lw-config/src/config.rs, testdata/compat/session-fields.txt, CHANGELOG.md, src/web/ui/src/api/**, src/cli/mod.rs, crates/lw-core/src/verdict/mod.rs, crates/lw-core/src/lib.rs, crates/lw-check/src/lib.rs, crates/lw-config/src/lib.rs, crates/lw-store/src/lib.rs, crates/lw-session/src/lib.rs

## How to check

Full CI on the CI host.

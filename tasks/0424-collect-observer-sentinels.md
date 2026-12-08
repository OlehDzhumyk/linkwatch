---
id: 0424
title: Observer sentinels during the run: uevents, rfkill, power supply, CPU throttle, PCIe bus errors
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory H9-H12, gap G9. Merges 0219 (power source).
Adapter re-plug and USB reset, rfkill, battery mode, CPU throttle and PCIe bus errors are seen by
`check` only or not at all. Kernel uevents (`NETLINK_KOBJECT_UEVENT`) need no permission.
Model: Sonnet. Kind: collector.

## Done when

- [ ] uevents: subsystem `usb` and `net`, actions add, remove, bind, unbind, with driver name only (no serial, no vendor string).
- [ ] Every 10 s: rfkill soft and hard per radio; power supply online and status; cpufreq current and max, thermal throttle counters; every 60 s: PCIe bus error counters of the network devices.
- [ ] A uevent remove or unbind of a monitored adapter feeds the existing `driver_reset` alert (cause value additive).
- [ ] 0219 is closed as merged (the coordinator moves it).
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/**, crates/lw-run/src/**, crates/lw-model/src/**, testdata/compat/**, CHANGELOG.md, tasks/0424-*.md

## How to check

Full CI on the CI host.

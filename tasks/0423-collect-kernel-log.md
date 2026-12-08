---
id: 0423
title: Kernel log reader with a fixed template list feeding observer host alerts
status: todo
priority: p2
size: m
depends:
branch:
---

## Why

Design: [docs/design/EVIDENCE-AND-CANARY.md](../docs/design/EVIDENCE-AND-CANARY.md), inventory H8, gap G8, owner question 2.
A Wi-Fi firmware restart with the same `ifindex` (HOST-ISOLATION H2), a USB reset (H3), a
`NETDEV WATCHDOG` transmit timeout, PCIe bus errors and OOM kills are in the kernel log only. The
unit blocks the kernel log today (`ProtectKernelLogs=yes`, `PrivateDevices=yes`).
Model: Opus (new capability, privacy of free text). Kind: collector.

## Done when

- [ ] Owner answer to question 2 written in the task; the unit and `docs/INSTALL.md` changed only as answered.
- [ ] A fixed template list (driver firmware restart, USB disconnect and reset, transmit timeout, PCIe bus error, OOM kill); each hit stored as a template id plus typed fields (driver, interface); the raw line is never stored.
- [ ] A hit on a monitored interface becomes a `driver_reset` host alert with a new `cause` value (additive), so the existing observer attribution uses it; no new `Verdict`.
- [ ] Without permission: one "not seen" line, no error loop.
- [ ] New recorded fields are optional and additive; `testdata/compat/session-fields.txt` gets the new entries (C4).
- [ ] A fake source (files in a temp dir or recorded netlink bytes) drives the tests; no device in CI.
- [ ] A missing source (no permission, no file, not Linux) is recorded as unknown, never good, and is listed as "not seen" for the evidence bundle.
- [ ] Cost measured on the CI host (CPU per hour, bytes per day) and written in the task result.
- [ ] No golden `expect*.json` / `snapshot*.json` change, or each entry explained.
- [ ] Owned files: crates/lw-sense/src/kmsg*.rs, crates/lw-sense/src/lib.rs, crates/lw-run/src/**, crates/lw-model/src/**, deploy/linkwatch.service, docs/INSTALL.md, testdata/compat/**, CHANGELOG.md, tasks/0423-*.md

## How to check

Full CI on the CI host; security review of the unit change; privacy check of the template fields.

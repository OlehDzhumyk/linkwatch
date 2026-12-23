---
id: 0239
title: A8: one typed interface for router and modem telemetry before the first adapter
status: dropped
priority: p3
size: s
depends: 0133
branch:
---

## Why

Blocked (2026-12-22): the owner has no OpenWrt router, so nothing is built now (D1, option a). The
decisions D2 to D5 wait until a router for the test is there.

Spec (2026-12-22, draft for the owner): [docs/design/router-telemetry.md](../docs/design/router-telemetry.md).
It proposes types and one merged sample only, no trait (section 3.1). The owner decides (D1, D2).

Architecture note 2026-12-03: tasks 0233 (router adapters) and 0234 (line statistics) would each
bring vendor data into the analysis. Without one interface the rules start to depend on a vendor.
Define in `lw-model` typed telemetry events and readings (router reboot with reason, WAN down/up,
CPU/memory/conntrack, line levels: DOCSIS, DSL, GPON, LTE) and one trait (or a record stream) that an
adapter fills; the analysis reads only these types. UPnP IGD (exists) becomes the first source.

Scenarios: (1) the UPnP source fills the new types and the report is unchanged (golden). (2) a fake
adapter in a test emits a reboot event and the existing reboot rule uses it.

Model: Sonnet. Kind: preparation (decided by the coordinator for the owner, 2026-12-03).

## Done when

- [ ] Types and trait in lw-model; UPnP uses them; no golden change; 0233 and 0234 depend on this task.

## How to check

`TARGET_VOLUME=lw-target-0239 scripts/ci.sh --docker`.
Files you own: `crates/lw-model/src/**`, `crates/lw-router/src/**`, `crates/lw-core/src/**`, `tasks/0239-*.md`, `tasks/0233-*.md`, `tasks/0234-*.md`.

## Dropped

Merged into 0233 as its first step (owner 2026-12-23).

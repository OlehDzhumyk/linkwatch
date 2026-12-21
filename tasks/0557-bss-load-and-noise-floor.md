---
id: 0557
title: Record the BSS Load of access points and the noise floor
status: todo
priority: p1
size: s
depends:
branch:
---

## Why

Owner 2026-12-21. During a bad half hour the channel was busy 20 % and the record could not say more. An access point can announce its client count and channel utilisation (802.11 BSS Load element). We do not read it. The code reads the noise floor, but the `mt7921e` adapter of the lab reports none (0 of 38 survey entries).

## Done when

- [ ] A scan record holds BSS Load (station count, channel utilisation) when the access point sends it. Absent is absent, not zero.
- [ ] The noise floor is recorded when the driver gives it. The report says "not available from this adapter" when it does not.
- [ ] Old sessions read as before (new fields are optional). No golden file changes.

## How to check

Parser rows for the element (present, absent, short). Model: Opus (session format).
